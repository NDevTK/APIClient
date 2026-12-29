//! What a row of a request shows at a glance: each part of it that has a name with one value that can be sent there, and what an attacker can
//! do with it. The detail (record_detail.rs) has every value and what each has to be.

use apiclient_view::endpoint::{Basis, GroupParam, GroupRow, ObservedRow};
use apiclient_view::surface::{ApiRow, AttackerRoots, PartKind, RecordClass};

use apiclient_view::unknown::Span;

use crate::field_values::FieldValues;
use crate::panel_state::{Attack, Field};
use crate::plain_words;
use crate::send_form::{self, parts_of, parts_sent};

/// The order that a request is written in.
const PARTS: [&str; 4] = ["address", "path", "query", "body"];

/// Several of one name are one: with the first value that is known, and an attacker's where one is.
fn joined(all: impl Iterator<Item = Field>) -> Vec<Field> {
    let mut one: Vec<Field> = Vec::new();
    for field in all {
        let is_it = |of: &&mut Field| (of.part, &of.name) == (field.part, &field.name);
        match one.iter_mut().find(is_it) {
            None => one.push(field),
            Some(held) => {
                held.is_attackers |= field.is_attackers;
                // One that somebody has is a better example.
                if held.example.is_none() || held.is_made && field.example.is_some() {
                    (held.example, held.is_made) = (field.example, field.is_made);
                    (held.is_open, held.is_left_out) = (field.is_open, field.is_left_out);
                }
            }
        }
    }
    one.sort_by_key(|field| PARTS.iter().position(|part| *part == field.part));
    one
}

/// The same with the values that each has over all requests.
pub fn with_values(mut fields: Vec<Field>, values: &[FieldValues]) -> Vec<Field> {
    /// How many a row says: it is read at a glance.
    const SAID: usize = 3;
    for field in &mut fields {
        let is_its = |of: &&FieldValues| (of.way.part, &of.name) == (field.part, &field.name);
        let Some(of) = values.iter().find(is_its) else {
            continue;
        };
        let is_empty = field.example.as_ref().is_none_or(String::is_empty);
        if let Some(first) = of.values.first().filter(|_| is_empty || field.is_made) {
            field.example = Some(first.text.clone());
            (field.is_made, field.is_left_out) = (false, false);
        }
        if of.values.len() > 1 {
            let texts = of.values.iter().map(|of| of.text.clone());
            field.values = texts.take(SAID).collect();
            field.more = of.values.len() - field.values.len();
            field.is_list = of.is_list;
        }
    }
    fields
}

/// What a form has for the parts, and the names of what no text can say.
fn shown((fields, fixed): (Vec<send_form::Field>, Vec<String>)) -> impl Iterator<Item = Field> {
    let filled = fields
        .into_iter()
        .filter(|field| PARTS.contains(&field.part));
    let filled = filled.map(|field| Field {
        part: field.part,
        name: field.name,
        example: field.value.filter(|_| !field.is_left_out),
        is_attackers: field.attacker,
        is_made: field.is_made,
        is_open: field.is_open,
        is_left_out: field.is_left_out,
        values: Vec::new(),
        more: 0,
        is_list: false,
    });
    filled.chain(fixed.into_iter().map(|name| Field {
        part: "body",
        name,
        example: Some("a file or bytes".to_owned()),
        is_attackers: false,
        is_made: false,
        is_open: false,
        is_left_out: false,
        values: Vec::new(),
        more: 0,
        is_list: false,
    }))
}

pub fn of(a: &ApiRow) -> Vec<Field> {
    marked(joined(shown(parts_of(a))), &[a])
}

/// Where a record says that its address or its body is an attacker's and no value of it says which part, that stands before them.
fn marked(mut fields: Vec<Field>, records: &[&ApiRow]) -> Vec<Field> {
    let has = |fields: &[Field], parts: &[&str]| {
        let mut all = fields.iter();
        all.any(|field| field.is_attackers && parts.contains(&field.part))
    };
    let roots = || records.iter().filter_map(|a| a.attacker.as_ref());
    let body = roots().any(|roots| !roots.body.is_empty()) && !has(&fields, &["body"]);
    let address =
        roots().any(|roots| !roots.address.is_empty()) && !has(&fields, &["path", "query"]);
    // An address that is an attacker's from where it begins has no part with a name.
    let mut aimed = records.iter().filter_map(|a| aims(a));
    if address && let Some((name, example)) = aimed.next() {
        let whole = Field {
            part: "address",
            name,
            example,
            is_attackers: true,
            is_made: false,
            is_open: false,
            is_left_out: false,
            values: Vec::new(),
            more: 0,
            is_list: false,
        };
        fields.insert(0, whole);
    }
    let address = address && !has(&fields, &["address"]);
    let parts = [body.then_some("body"), address.then_some("address")];
    for part in parts.into_iter().flatten() {
        let at = fields.iter().position(|field| field.part == part);
        let whole = Field {
            part,
            name: String::new(),
            example: None,
            is_attackers: true,
            is_made: false,
            is_open: false,
            is_left_out: false,
            values: Vec::new(),
            more: 0,
            is_list: false,
        };
        fields.insert(
            at.unwrap_or(if part == "body" { fields.len() } else { 0 }),
            whole,
        );
    }
    fields
}

pub fn sent(o: &ObservedRow) -> Vec<Field> {
    joined(o.requests.iter().flat_map(|r| shown(parts_sent(r))))
}

/// Those of an endpoint, whose path is that of its template: its records' unknowns stand there in their order. The rest are the fields of one
/// request of it, the first that the page itself sent or else the best of the records, and how many of the others have more.
pub fn endpoint(
    g: &GroupRow,
    records: &[&ApiRow],
    observed: &[&ObservedRow],
) -> (Vec<Field>, usize) {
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
    // Where no path had a value, what stands for one in a record of it.
    let stands = |of: &GroupParam| {
        let at = computed.iter().position(|name| *name == of.name)?;
        let mut all = own.iter().filter_map(|fields| {
            let mut fields = fields.iter().filter(|field| is_path(field));
            fields.nth(at)?.example.clone()
        });
        all.next()
    };
    let path = g.params.iter().map(|p| {
        let example = p.values.first().cloned().or_else(|| stands(p));
        Field {
            part: "path",
            name: p.name.clone(),
            is_attackers: attackers.contains(&p.name.as_str()),
            is_made: p.values.is_empty() && example.is_some(),
            example,
            is_open: false,
            is_left_out: false,
            values: Vec::new(),
            more: 0,
            is_list: false,
        }
    });
    let path: Vec<Field> = path.collect();
    let is_part = |field: &Field| !is_path(field) && !field.name.is_empty();
    let all = observed.iter().map(|o| sent(o)).chain(own);
    let mut all: Vec<Vec<Field>> = all.collect();
    all.iter_mut().for_each(|fields| fields.retain(is_part));
    let best = match all.is_empty() {
        true => Vec::new(),
        false => all.remove(0),
    };
    let is_its = |field: &Field| {
        let mut own = best.iter();
        own.any(|own| (own.part, &own.name) == (field.part, &field.name))
    };
    let others = all
        .iter()
        .filter(|fields| !fields.iter().all(is_its))
        .count();
    let same = all.iter().flatten().filter(|field| is_its(field)).cloned();
    let rest = best.iter().cloned().chain(same);
    (
        marked(joined(path.into_iter().chain(rest)), records),
        others,
    )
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
    choice(a).map(|of| of.attack)
}

/// The same of the requests of one endpoint, without those that say no more than another does.
pub fn attacks(all: &[&ApiRow]) -> Vec<Attack> {
    let mut most: Vec<Choice> = Vec::new();
    for of in all.iter().filter_map(|a| choice(a)) {
        if !most.iter().any(|other| other.has_all(&of)) {
            most.retain(|other| !of.has_all(other));
            most.push(of);
        }
    }
    most.into_iter().map(|of| of.attack).collect()
}

/// How many parts of the request an attacker chooses.
pub fn count_chosen(a: &ApiRow) -> usize {
    let of = |roots: &AttackerRoots| {
        usize::from(!roots.address.is_empty())
            + roots.headers.len()
            + usize::from(!roots.body.is_empty())
    };
    a.attacker.as_ref().map_or(0, of)
}

/// What an attacker aims the request with, behind no more of the page's own than a scheme, and what stood there in a run: such a one goes to their server too.
fn aims(a: &ApiRow) -> Option<(String, Option<String>)> {
    let mut spans = a.address.iter();
    let is_scheme = |of: &&Span| {
        of.unknown.is_none()
            && matches!(
                of.text.as_deref(),
                Some("http:" | "https:" | "//" | "http://" | "https://")
            )
    };
    let first = spans.find(|of| !is_scheme(of))?;
    let unknown = first.unknown.as_ref().filter(|of| of.is_attackers())?;
    let read = unknown.reads.iter().find(|read| read.is_attackers)?;
    let name = match unknown.member() {
        Some(name) => name.to_owned(),
        None => plain_words::short_source(&read.source, &a.partition),
    };
    Some((name, first.text.clone()))
}

struct Choice {
    attack: Attack,
    /// None where an attacker does no more than have the page send it.
    parts: Vec<String>,
    through: Vec<String>,
    waits: bool,
}

impl Choice {
    /// Whether it says all that the other does.
    fn has_all(&self, other: &Choice) -> bool {
        let of = |all: &[String], some: &[String]| some.iter().all(|one| all.contains(one));
        self.attack.is_relevant >= other.attack.is_relevant
            && self.waits <= other.waits
            && of(&self.parts, &other.parts)
            && of(&self.through, &other.through)
    }
}

fn choice(a: &ApiRow) -> Option<Choice> {
    let is_relevant = a.class == RecordClass::SecurityApi;
    let short = |names: &[String]| {
        let mut all: Vec<String> = Vec::new();
        for of in names {
            let of = plain_words::short_source(of, &a.partition);
            if !all.contains(&of) {
                all.push(of);
            }
        }
        all
    };
    let through = |all: &[String]| match all.is_empty() {
        true => String::new(),
        false => format!(", through {}", all.join(", ")),
    };
    // What the page asks for by itself too is no attacker's for being asked for.
    let is_own = a.sent_here.method.as_deref() == Some(&a.method.spelled());
    if a.part.part == PartKind::Triggered && is_own {
        return None;
    }
    if a.part.part == PartKind::Triggered {
        let names = a.input_class.iter().flatten();
        let names: Vec<String> = names.map(|input| input.source.clone()).collect();
        let no_change = match a.safe_method {
            true => ". Its method asks for no change",
            false => "",
        };
        let names = short(&names);
        let said = format!("An attacker can trigger this{}{no_change}", through(&names));
        return Some(Choice {
            attack: Attack { said, is_relevant },
            parts: Vec::new(),
            through: names,
            waits: false,
        });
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
    let names = short(&names);
    let act = match roots.victim_act {
        true => ", once the person acts on the page",
        false => "",
    };
    let said = match aims(a).is_some() {
        true => format!(
            "An attacker picks where it goes, their own server too{}{act}",
            through(&names)
        ),
        false => format!(
            "An attacker can shape its {}{}{act}",
            listed(&parts),
            through(&names)
        ),
    };
    Some(Choice {
        attack: Attack { said, is_relevant },
        parts,
        through: names,
        waits: roots.victim_act,
    })
}
