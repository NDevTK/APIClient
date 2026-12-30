//! What a row of a request shows at a glance: each part of it that has a name with one value that can be sent there, and what of
//! an attacker's reaches it. The detail (record_detail.rs) has every value and what each has to be.

use std::cmp::Reverse;
use std::collections::HashMap;

use apiclient_view::endpoint::{Basis, GroupParam, GroupRow, ObservedRequest, ObservedRow};
use apiclient_view::surface::{ApiRow, AttackerRoots};

use apiclient_view::unknown::Span;

use crate::field_values::FieldValues;
use crate::panel_state::Field;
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
                held.attacker = held.attacker.take().or(field.attacker);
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

/// Whether a part has no name but its place: what plain_words.rs calls one that nothing names.
fn is_nameless(name: &str) -> bool {
    let first = name.split(' ').next().unwrap_or_default();
    let rest = &name[first.len()..];
    let is_numbered = rest.is_empty() || rest[1..].bytes().all(|byte| byte.is_ascii_digit());
    matches!(first, "path" | "value" | "argument") && is_numbered
}

/// An address with the values of its path that tell more there than beside it, and the fields without them: the one value of a part that has no name of
/// its own, or that the address begins with, stands in its place, and one that stands there already is not said again. `computed`: the names of the parts that
/// stand there as `<name>`, in their order, which their fields have from there.
pub fn in_address(
    address: String,
    mut fields: Vec<Field>,
    computed: &[&str],
) -> (String, Vec<Field>) {
    let (path, query) = match address.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (&address[..], None),
    };
    // Between two of these are a name and what stands behind it.
    let mut pieces = path.split('<');
    let first = pieces.next().unwrap_or_default();
    let named: Vec<(&str, &str)> = pieces.filter_map(|of| of.split_once('>')).collect();
    if named.len() != computed.len() {
        return (address, fields);
    }
    let known = |field: &Field| {
        let is_one = field.values.is_empty() && !field.is_made && !field.is_left_out;
        let of = field.example.as_ref().filter(|of| !of.is_empty())?;
        (is_one && field.attacker.is_none()).then(|| of.clone())
    };
    let mut own = first.to_owned();
    for ((name, behind), computed) in named.iter().zip(computed) {
        let is_its = |field: &Field| field.part == "path" && field.name == *computed;
        let at = fields.iter().position(is_its);
        let is_first = matches!(&own[..], "" | "https://" | "http://");
        let value = at.and_then(|at| known(&fields[at]));
        match (at, value) {
            (Some(at), Some(value)) if is_first || is_nameless(name) => {
                own += &value;
                fields.remove(at);
            }
            (at, _) => {
                own += &format!("<{name}>");
                if let Some(at) = at {
                    fields[at].name = (*name).to_owned();
                }
            }
        }
        own += behind;
    }
    fields.retain(|field| {
        let is_there = |value: String| own.split('/').any(|part| part == value);
        field.part != "path" || !known(field).is_some_and(is_there)
    });
    if let Some(query) = query {
        own += &format!("?{query}");
    }
    (own, fields)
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
        attacker: field.attacker,
        is_made: field.is_made,
        is_open: field.is_open,
        is_left_out: field.is_left_out,
        ..Field::default()
    });
    filled.chain(fixed.into_iter().map(|name| Field {
        part: "body",
        name,
        example: Some("a file or bytes".to_owned()),
        ..Field::default()
    }))
}

pub fn of(a: &ApiRow) -> Vec<Field> {
    marked(joined(shown(parts_of(a))), &[a])
}

/// Where a record says that its address or its body is an attacker's and no value of it says which part, that stands before them.
fn marked(mut fields: Vec<Field>, records: &[&ApiRow]) -> Vec<Field> {
    let has = |fields: &[Field], parts: &[&str]| {
        let mut all = fields.iter();
        all.any(|field| field.attacker.is_some() && parts.contains(&field.part))
    };
    let roots = || records.iter().filter_map(|a| a.attacker.as_ref());
    let origin = records.first().map_or("", |a| &a.partition[..]);
    let short = |names: &[String]| {
        let mut all: Vec<String> = Vec::new();
        for of in names
            .iter()
            .map(|name| plain_words::short_source(name, origin))
        {
            if !all.contains(&of) {
                all.push(of);
            }
        }
        (!all.is_empty()).then(|| all.join(", "))
    };
    let body = roots().find_map(|roots| short(&roots.body));
    let body = body.filter(|_| !has(&fields, &["body"]));
    let address = roots().find_map(|roots| short(&roots.address));
    let address = address.filter(|_| !has(&fields, &["path", "query"]));
    // An address that is an attacker's from where it begins has no part with a name.
    let mut aimed = records.iter().filter_map(|a| aims(a));
    if let Some(by) = &address
        && let Some((name, example)) = aimed.next()
    {
        let whole = Field {
            part: "address",
            name,
            example,
            attacker: Some(by.clone()),
            ..Field::default()
        };
        fields.insert(0, whole);
    }
    let address = address.filter(|_| !has(&fields, &["address"]));
    let parts = [("body", body), ("address", address)];
    for (part, by) in parts.into_iter().filter_map(|(part, by)| Some((part, by?))) {
        let at = fields.iter().position(|field| field.part == part);
        let whole = Field {
            part,
            name: String::new(),
            example: None,
            attacker: Some(by),
            ..Field::default()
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

/// Those of an endpoint, whose path is that of its template: its records' unknowns stand there in their order. The rest are the fields of all that the
/// page sent there and of all records, those first that the most forms have. Each record is a form of its own, and of what was sent what is
/// `true`.
pub fn endpoint(
    g: &GroupRow,
    records: &[&ApiRow],
    sent: &[(&ObservedRequest, bool)],
) -> Vec<Field> {
    let own: Vec<Vec<Field>> = records.iter().map(|a| of(a)).collect();
    let computed: Vec<&str> = {
        let all = g.params.iter().filter(|p| p.basis == Basis::Computed);
        all.map(|p| p.name.as_str()).collect()
    };
    let is_path = |field: &Field| field.part == "path";
    let attackers: Vec<(&str, &String)> = own
        .iter()
        .flat_map(|fields| fields.iter().filter(|f| is_path(f)).enumerate())
        .filter_map(|(k, field)| {
            let name = computed.get(k).or(computed.last()).copied();
            Some((name?, field.attacker.as_ref()?))
        })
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
            attacker: attackers
                .iter()
                .find(|(name, _)| *name == p.name)
                .map(|(_, by)| (*by).clone()),
            is_made: p.values.is_empty() && example.is_some(),
            example,
            ..Field::default()
        }
    });
    let path: Vec<Field> = path.collect();
    let is_part = |field: &Field| !is_path(field) && !field.name.is_empty();
    let sent = sent
        .iter()
        .map(|(r, is_first)| (joined(shown(parts_sent(r))), *is_first));
    let own = own.into_iter().map(|fields| (fields, true));
    let all: Vec<(Vec<Field>, bool)> = sent.chain(own).collect();
    let forms = all.iter().filter(|(_, is_first)| *is_first).count();
    let mut counts: HashMap<(&str, &str), usize> = HashMap::new();
    for field in all.iter().filter(|of| of.1).flat_map(|of| &of.0) {
        *counts.entry((field.part, &field.name)).or_default() += 1;
    }
    let rest = all.iter().flat_map(|of| &of.0);
    let rest = joined(rest.filter(|field| is_part(field)).cloned()).into_iter();
    let mut rest: Vec<Field> = rest
        .map(|field| {
            // One that is no form of its own may have had another field once.
            let has = counts.get(&(field.part, &field.name[..]));
            let has = has.copied().unwrap_or(1);
            Field {
                among: (has < forms).then_some((has, forms)),
                ..field
            }
        })
        .collect();
    // One that each form has stands with none.
    rest.sort_by_key(|field| Reverse(field.among.map_or(forms, |(has, _)| has)));
    marked(joined(path.into_iter().chain(rest)), records)
}

/// Whether an attacker has the page make one of these requests of an endpoint that it does not make by itself, and by what they put where.
pub fn reach(all: &[&ApiRow]) -> Option<String> {
    let runs: Vec<_> = all.iter().filter_map(|a| Some((a, a.reached()?))).collect();
    let mut through: Vec<String> = Vec::new();
    for (a, (source, text)) in runs
        .iter()
        .flat_map(|(a, run)| run.through.iter().map(move |of| (a, of)))
    {
        let said = plain_words::put_in(source, text, &a.partition);
        if !through.contains(&said) {
            through.push(said);
        }
    }
    let (first, others) = through.split_first()?;
    let others = match others.len() {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    let act = match runs.iter().all(|(a, _)| a.needs_person()) {
        true => ", once the person acts on the page",
        false => "",
    };
    Some(format!("Attacker reachable, through {first}{others}{act}"))
}

/// How many parts of the request an attacker's input reaches.
pub fn count_chosen(a: &ApiRow) -> usize {
    let of = |roots: &AttackerRoots| {
        usize::from(!roots.address.is_empty())
            + roots.headers.len()
            + usize::from(!roots.body.is_empty())
    };
    a.attacker.as_ref().map_or(0, of)
}

/// What an attacker aims the request with, behind no more of the page's own than a scheme, and what stood there in a run: such a one goes to their server too.
pub fn aims(a: &ApiRow) -> Option<(String, Option<String>)> {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn part(name: &str, example: &str, is_made: bool) -> Field {
        Field {
            part: "path",
            name: name.to_owned(),
            example: Some(example.to_owned()),
            is_made,
            ..Field::default()
        }
    }

    #[test]
    fn an_address_has_what_has_no_name_of_its_own() {
        let of = |address: &str, fields: Vec<Field>, computed: &[&str]| {
            let (own, fields) = in_address(address.to_owned(), fields, computed);
            let left: Vec<String> = fields.into_iter().map(|field| field.name).collect();
            (own, left.join(", "))
        };
        let is = |own: &str, left: &str| (own.to_owned(), left.to_owned());
        let two = || {
            vec![
                part("path", "torvalds", false),
                part("path 2", "linux", false),
            ]
        };
        assert_eq!(
            of("/<path>/<path>/refs", two(), &["path", "path 2"]),
            is("/torvalds/linux/refs", "")
        );
        // One that has a name keeps that, which its field has from there.
        let owner = vec![part("argument 1", "me", false)];
        assert_eq!(
            of("/of/<owner>?a=1", owner, &["argument 1"]),
            is("/of/<owner>?a=1", "owner")
        );
        let address = vec![part("url", "https://a.test/x", false)];
        assert_eq!(
            of("<url>/y", address, &["url"]),
            is("https://a.test/x/y", "")
        );
        // What nobody has is no part of an address that somebody reads.
        let made = vec![part("value", "id", true)];
        assert_eq!(
            of("/of/<value>", made, &["value"]),
            is("/of/<value>", "value")
        );
        // A part that the address has as it is.
        let there = vec![part("release id", "2026", false)];
        assert_eq!(of("/releases/2026", there, &[]), is("/releases/2026", ""));
    }
}
