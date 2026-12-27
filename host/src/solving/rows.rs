//! What a renderer says of a page, as the solver panel's rows. The renderer states facts; what class a record is of, whose part in
//! it an attacker has, and what its address names, is read from them here.
//!
//! Residual: the parts of a body that a source gave are shown as their examples, without what they are. The reader of a body's
//! structure (zone/src/sent_body.rs) is to say which units each value stands for. It shows as a field of a JSON body that a send
//! does not offer to fill from its source.
//! Residual: what a path was asked is shown as whether its texts give all the answers, and not as the questions. The panel's detail
//! of a record gets them as a list of its own. It shows as a record that says "forced" and not what for.

use apiclient_messages::Credentials;
use apiclient_messages::records::{
    Class, Content, Finding, Kept, Key, Need, Record, Run, SourceOf, Step, What,
};
use apiclient_view::attack;
use apiclient_view::endpoint::{Operation, RequestKind};
use apiclient_view::identity::{Identity, Kind};
use apiclient_view::surface::{
    ApiRow, AttackerPart, AttackerRoots, Construct, Domain, Example, FindingRow, Header,
    InputClass, LeftRequest, Location, Param, PartKind, Provenance, RecordClass, RequestPart,
    SentHere, SourceInput, UrlAuthority,
};
use apiclient_view::unknown::{How, Read, Span, Unknown, spelled};
use apiclient_zone::egress_policy::method_is_safe;
use apiclient_zone::{groups, operation, sent_body};
use crypto::digest::EvpMd;
use fetch_metadata::Destination;
use std::collections::BTreeSet;

/// The page that is solved, by the zone's record of it.
pub struct Solved<'a> {
    pub address: &'a str,
    /// Its origin, serialized.
    pub partition: &'a str,
}

/// An identity over fields of which none is mistaken for two: each stands behind its length.
fn identity(kind: Kind, fields: &[&[u8]]) -> Identity {
    let mut all = Vec::new();
    for field in fields {
        all.extend((field.len() as u64).to_le_bytes());
        all.extend_from_slice(field);
    }
    let digest = EvpMd::Sha256.digest(&all);
    let digest = u128::from_be_bytes(digest[..16].try_into().expect("half of it"));
    Identity { kind, digest }
}

pub fn gap(what: &str) -> Construct {
    Construct {
        message: what.to_owned(),
    }
}

/// Whose site an attacker's page is of where nothing asks for another: renderer/solver/src/step.rs.
const ATTACKER: &str = "attacker.test";

fn act(gesture: attack::Gesture, on: &str) -> attack::Step {
    attack::Step::Act(attack::Act {
        gesture,
        on: Some(on.to_owned()),
        frames: Vec::new(),
    })
}

/// A step of an attack, from the solver's words to what shows it.
fn step(of: &Step) -> attack::Step {
    match of {
        Step::Open {
            address,
            name,
            referrer,
        } => attack::Step::Open {
            address: address.to_string(),
            place: attack::Place::Window(name.as_ref().map(|name| name.to_string())),
            from: referrer.as_ref().map(|from| from.to_string()),
        },
        Step::Serve {
            method,
            address,
            body,
        } => attack::Step::Serve {
            method: method.to_string(),
            address: address.to_string(),
            body: body.to_string(),
        },
        Step::Post { data, from } => {
            let host = from.strip_prefix("https://").unwrap_or(from);
            attack::Step::Post {
                // What no reader takes is told as its text.
                data: super::posted::read(data)
                    .unwrap_or_else(|| attack::Data::Text(data.to_string())),
                to: None,
                from: (host != ATTACKER).then(|| attack::Sender {
                    origin: from.to_string(),
                    is_registered: !host.ends_with(&format!(".{ATTACKER}")),
                }),
            }
        }
        Step::Click { on } => act(attack::Gesture::Click, on),
        Step::Press { on, key } => {
            let key = match key {
                Key::Enter => attack::Key::Enter,
                Key::Space => attack::Key::Space,
            };
            act(attack::Gesture::KeyClick(key), on)
        }
    }
}

pub fn finding(page: &Solved<'_>, finding: &Finding) -> FindingRow {
    let sink = &*finding.sink;
    let names: Vec<&str> = finding.sources.iter().map(|name| &**name).collect();
    let attack = finding.steps.iter().map(step);
    let attack: Vec<attack::Step> = attack.collect();
    let path = page.address.split(['?', '#']).next().unwrap_or_default();
    let mut fields = vec![path.as_bytes(), sink.as_bytes()];
    fields.extend(names.iter().map(|name| name.as_bytes()));
    // What of the attack a person looks for in the page's address or its window's name.
    let opened = finding.steps.iter().find_map(|step| match step {
        Step::Open { address, name, .. } => Some(name.as_ref().unwrap_or(address).to_string()),
        _ => None,
    });
    FindingRow {
        partition: page.partition.to_owned(),
        identity: identity(Kind::Finding, &fields),
        class: match finding.request {
            Some(_) => RecordClass::RequestFinding,
            None => RecordClass::SinkFinding,
        },
        sink: sink.to_owned(),
        sources: names.iter().map(|name| (*name).to_owned()).collect(),
        poc: opened.expect("the conversation heard no other"),
        request: finding.request.as_ref().map(|left| LeftRequest {
            method: left.method.to_string(),
            url: left.address.to_string(),
            credentials: credentials(&left.credentials),
        }),
        input_class: names
            .iter()
            .map(|name| SourceInput {
                source: (*name).to_owned(),
                class: InputClass::Domain,
            })
            .collect(),
        not_asked: if finding.not_asked {
            vec![RequestPart::Query]
        } else {
            Vec::new()
        },
        policies: finding.policies.iter().map(|of| of.to_string()).collect(),
        attack,
    }
}

fn is_attackers(source: &SourceOf) -> bool {
    source.class != Class::Other
}

/// The names on the way that a JSON pointer (RFC 6901) goes.
fn way(pointer: &str) -> Vec<String> {
    let names = pointer.split('/').skip(1);
    names
        .map(|name| name.replace("~1", "/").replace("~0", "~"))
        .collect()
}

/// What a part that is not the page's own was read from.
fn unknown(record: &Record, run: &Run) -> Option<Unknown> {
    if run.from.is_empty() && run.text.is_some() {
        return None;
    }
    let mut of = Unknown::default();
    for place in run.from.iter() {
        let Some(source) = record.sources.get(place.source as usize) else {
            continue;
        };
        of.add(Read {
            source: source.name.to_string(),
            is_attackers: is_attackers(source),
            path: place.path.as_deref().map(way).unwrap_or_default(),
            how: match place.kept {
                Kept::Same => How::Same,
                Kept::Decoded => How::Decoded,
                Kept::Made => How::Made,
            },
        });
    }
    Some(of)
}

fn example(run: &Run) -> &str {
    run.text.as_deref().unwrap_or_default()
}

fn whole(runs: &[Run]) -> String {
    runs.iter().map(example).collect()
}

/// The names of the attacker's sources of a text's parts.
fn attackers<'r>(record: &'r Record, runs: impl IntoIterator<Item = &'r Run>) -> Vec<String> {
    let of = runs.into_iter().flat_map(|run| run.from.iter());
    let of = of.filter_map(|place| record.sources.get(place.source as usize));
    let names: BTreeSet<&str> = of
        .filter(|of| is_attackers(of))
        .map(|of| &*of.name)
        .collect();
    names.into_iter().map(str::to_owned).collect()
}

/// The text as one part: the page's own, or what was read from all that its unknown parts were.
fn one(spans: &[Span]) -> Span {
    let unknowns: Vec<&Unknown> = spans.iter().filter_map(|of| of.unknown.as_ref()).collect();
    Span {
        text: spans.iter().map(|of| of.text.as_deref()).collect(),
        unknown: (!unknowns.is_empty()).then(|| Unknown::of(unknowns)),
    }
}

/// An address up to its query, and the parameters of that as the page spelled them.
struct Address {
    spans: Vec<Span>,
    params: Vec<Param>,
}

fn address(record: &Record, provenance: Provenance) -> Address {
    let mut spans = Vec::new();
    // The query cut into its fields.
    let mut query: Option<Vec<Vec<Span>>> = None;
    // An unknown that holds the `?` says no more of what is behind it: all of the address stands as it is.
    let mut is_whole = false;
    for run in record.address.iter() {
        let of = span(record, run);
        if query.is_none() {
            let cut = of.text.as_deref().and_then(|text| text.split_once('?'));
            let Some((path, behind)) = cut.filter(|_| of.unknown.is_none() && !is_whole) else {
                is_whole |= cut.is_some();
                spans.push(of);
                continue;
            };
            if !path.is_empty() {
                spans.push(Span::own(path));
            }
            query = Some(vec![Vec::new()]);
            if put(query.as_mut().expect("it begins here"), behind, None) {
                break;
            }
            continue;
        }
        let fields = query.as_mut().expect("it began before");
        let is_last = match &of.text {
            Some(text) => put(fields, text, of.unknown.as_ref()),
            None => {
                let field = fields.last_mut().expect("a query has a field");
                field.push(of);
                false
            }
        };
        if is_last {
            break;
        }
    }
    let params = query.unwrap_or_default().into_iter();
    Address {
        spans,
        params: params
            .filter_map(|field| param(&field, provenance))
            .collect(),
    }
}

/// What ECMAScript's ToString makes of a value that is no text, as an address spells it.
const NO_VALUES: [&str; 3] = ["undefined", "null", "[object%20Object]"];

/// The parts of an address that a forced path made, where a whole segment that is the text of no value is an unknown of which nothing
/// is known. Live pages of 2026-12-27 are the evidence: slack.com, spotify.com and tldraw.com had such segments on forced paths and
/// on no other, as `/api/app/invite/null` is where another path has the invitation's name.
fn without_values(spans: Vec<Span>) -> Vec<Span> {
    let last = spans.len().saturating_sub(1);
    let mut all = Vec::new();
    for (i, span) in spans.into_iter().enumerate() {
        let text = span.text.as_deref().filter(|_| span.unknown.is_none());
        let Some(text) = text else {
            all.push(span);
            continue;
        };
        let mut own = String::new();
        let mut rest = text.split('/').enumerate().peekable();
        while let Some((k, segment)) = rest.next() {
            let is_whole = (k > 0 || i == 0) && (rest.peek().is_some() || i == last);
            if k > 0 {
                own.push('/');
            }
            if !(is_whole && NO_VALUES.contains(&segment)) {
                own += segment;
                continue;
            }
            if !own.is_empty() {
                all.push(Span::own(std::mem::take(&mut own)));
            }
            all.push(Span {
                text: None,
                unknown: Some(Unknown::default()),
            });
        }
        if !own.is_empty() {
            all.push(Span::own(own));
        }
    }
    all
}

/// Puts a part of a query to its fields, up to a `#`: whether there was one.
fn put(fields: &mut Vec<Vec<Span>>, text: &str, unknown: Option<&Unknown>) -> bool {
    let (text, is_last) = match text.split_once('#') {
        Some((text, _)) => (text, true),
        None => (text, false),
    };
    for (k, part) in text.split('&').enumerate() {
        if k > 0 {
            fields.push(Vec::new());
        }
        let field = fields.last_mut().expect("a query has a field");
        field.push(Span {
            text: Some(part.to_owned()),
            unknown: unknown.cloned(),
        });
    }
    is_last
}

/// A field of a query, unless it has no name.
fn param(field: &[Span], provenance: Provenance) -> Option<Param> {
    let of = one(field);
    let text: String = field.iter().filter_map(|of| of.text.as_deref()).collect();
    let (name, value) = text.split_once('=').unwrap_or((&text, ""));
    (!name.is_empty()).then(|| Param {
        name: name.to_owned(),
        location: Location::Query,
        unknown: of.unknown,
        examples: vec![Example {
            text: value.to_owned(),
            provenance,
        }],
        domain: Domain::default(),
    })
}

/// The weakest constraint that the path had on what an attacker's source holds.
fn input_class(needs: &[&Need]) -> InputClass {
    let of = needs.iter().map(|need| match (&need.what, need.yes) {
        (What::Equals { .. }, true) => InputClass::Exact,
        _ => InputClass::Domain,
    });
    of.max().unwrap_or(InputClass::Any)
}

/// What the request that a record became was asked for, where it became one.
pub struct AskedFor {
    /// Fetch §2.2.5 "destination".
    pub destination: Destination,
    pub is_prefetch: bool,
    pub credentials: Credentials,
}

/// Fetch §2.2.5 "credentials mode", as the standard spells it.
fn credentials(of: &Credentials) -> &'static str {
    match of {
        Credentials::Omit => "omit",
        Credentials::SameOrigin => "same-origin",
        Credentials::Include => "include",
    }
}

pub fn record(page: &Solved<'_>, record: &Record, asked: Option<&AskedFor>) -> ApiRow {
    let is_forced = record.unexplained > 0 || record.needs.iter().any(|need| need.given);
    let is_own = record.sources.iter().all(|of| of.is_visits);
    let provenance = match (is_forced, is_own) {
        (true, _) => Provenance::Forced,
        (false, false) => Provenance::Derived,
        (false, true) => Provenance::Observed,
    };
    let mut address = address(record, provenance);
    if provenance == Provenance::Forced {
        address.spans = without_values(address.spans);
    }
    let spans = |runs: &[Run]| -> Vec<Span> { runs.iter().map(|run| span(record, run)).collect() };
    let method = one(&spans(&record.method));
    // One that is not known may be any.
    let is_safe = method.unknown.is_none() && method_is_safe(&method.spelled());
    let headers = record.headers.iter().map(|of| Header {
        name: of.name.to_string(),
        value: spans(&of.value),
    });
    let body = record.body.as_ref().map(|body| match body {
        Content::Text { kind, runs } => sent_body::read(
            Some(&**kind).filter(|of| !of.is_empty()),
            whole(runs).as_bytes(),
        ),
        Content::Parts { .. } => sent_body::read(Some("multipart/form-data"), b""),
        Content::Bytes { .. } => sent_body::read(None, b"\0"),
    });
    let body_runs: Vec<&Run> = match &record.body {
        Some(Content::Text { runs, .. }) => runs.iter().collect(),
        Some(Content::Parts { parts }) => {
            let of = parts.iter();
            of.flat_map(|part| part.name.iter().chain(part.value.iter()))
                .collect()
        }
        _ => Vec::new(),
    };
    let in_headers = record.headers.iter().filter_map(|of| {
        let names = attackers(record, of.value.iter());
        (!names.is_empty()).then(|| (of.name.to_string(), names))
    });
    let roots = AttackerRoots {
        address: attackers(record, record.address.iter()),
        headers: in_headers.collect(),
        body: attackers(record, body_runs.iter().copied()),
        victim_act: false,
    };
    let is_shaped =
        !(roots.address.is_empty() && roots.headers.is_empty() && roots.body.is_empty());
    // It is sent only where an attacker's source holds another text than on the visit, and nothing else had to be given.
    let of_attacker = |of: &SourceOf| is_attackers(of) && !of.is_visits;
    let is_attackers_alone = record
        .sources
        .iter()
        .all(|of| of.is_visits || is_attackers(of));
    let is_triggered = !is_shaped
        && !is_forced
        && is_attackers_alone
        && !is_safe
        && record.sources.iter().any(of_attacker);
    let part = match (is_shaped, is_triggered, is_own && !is_forced) {
        (true, ..) => PartKind::Shaped,
        (_, true, _) => PartKind::Triggered,
        (_, _, true) => PartKind::Opened,
        _ => PartKind::None,
    };
    let operations = operations(body.as_ref(), &address.params);
    let first = address.spans.first().filter(|of| of.unknown.is_none());
    let first = first.and_then(|of| url::Url::parse(of.text.as_deref()?, None));
    // Where the page wrote the whole path, its query stands behind it.
    let written = record.address.first().map(example);
    let written = written.filter(|_| address.spans.len() == 1);
    let resolved = first.map(|of| {
        let whole = written.and_then(|of| url::Url::parse(of, None));
        whole.unwrap_or(of)
    });
    let is_same = resolved
        .as_ref()
        .map(|url| url.origin().to_string() == page.partition);
    let shape = spelled(&spans(&record.address));
    let body_spans: Vec<Span> = body_runs.iter().map(|run| span(record, run)).collect();
    let (spelled_method, body_shape) = (method.spelled(), spelled(&body_spans));
    let mut names: Vec<&[u8]> = record.headers.iter().map(|of| of.name.as_bytes()).collect();
    names.sort_unstable();
    let mut fields: Vec<&[u8]> = vec![
        spelled_method.as_bytes(),
        shape.as_bytes(),
        body_shape.as_bytes(),
    ];
    fields.extend(names);
    let is_attacked = is_shaped || is_triggered;
    let mut row = ApiRow {
        partition: page.partition.to_owned(),
        identity: identity(Kind::Endpoint, &fields),
        class: if is_attacked {
            RecordClass::SecurityApi
        } else {
            RecordClass::PlainApi
        },
        kind: match asked {
            Some(asked) if asked.is_prefetch || asked.destination != Destination::None => {
                RequestKind::Asset
            }
            _ => RequestKind::Call,
        },
        method,
        address: address.spans,
        resolved: resolved.map(|url| url.as_str().to_owned()),
        operations,
        operations_by_example: body_spans.iter().any(|of| of.unknown.is_some()),
        provenance,
        made_up: record.made_up.iter().map(|of| of.to_string()).collect(),
        uncalled: record.uncalled.as_ref().map(|of| of.to_string()),
        door: match asked.map(|asked| asked.destination) {
            Some(Destination::None) | None => "fetch".to_owned(),
            Some(destination) => destination.name().to_owned(),
        },
        attacker: is_shaped.then_some(roots),
        credentials: vec![asked.map(|asked| credentials(&asked.credentials).to_owned())],
        destinations: vec![
            match is_same {
                Some(true) => "same-origin",
                Some(false) => "cross-origin",
                None => "unknown",
            }
            .to_owned(),
        ],
        url_authority: UrlAuthority::Unknown,
        part: AttackerPart {
            part,
            victim_act: (part == PartKind::Opened).then_some(false),
        },
        safe_method: is_safe,
        input_class: Some(
            (0..)
                .zip(record.sources.iter())
                .filter(|(_, of)| is_attackers(of))
                .map(|(i, of)| {
                    let needs: Vec<&Need> = record
                        .needs
                        .iter()
                        .filter(|need| {
                            let mut places = need.of.iter().flat_map(|run| run.from.iter());
                            places.any(|place| place.source == i)
                        })
                        .collect();
                    SourceInput {
                        source: of.name.to_string(),
                        class: input_class(&needs),
                    }
                })
                .collect(),
        ),
        params: address.params,
        headers: headers.collect(),
        body,
        sent_here: SentHere::default(),
        sightings: 1,
    };
    if row.kind == RequestKind::Call && !groups::is_determined(&row) {
        row.kind = RequestKind::Undetermined;
    }
    row
}

fn span(record: &Record, run: &Run) -> Span {
    Span {
        text: run.text.as_ref().map(|text| text.to_string()),
        unknown: unknown(record, run),
    }
}

fn operations(body: Option<&apiclient_view::surface::Body>, params: &[Param]) -> Vec<Operation> {
    let composed = body.and_then(|body| match &body.content {
        apiclient_view::surface::BodyContent::Composed(composed) => Some(composed),
        apiclient_view::surface::BodyContent::Sent(_) => None,
    });
    let query: Vec<(&str, &str)> = params
        .iter()
        .map(|param| (&param.name[..], &param.examples[0].text[..]))
        .collect();
    let stated = operation::of(composed, &query).into_iter();
    stated.map(|stated| stated.operation).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_of_no_value_is_no_segment() {
        let id = || Span {
            text: None,
            unknown: Some(Unknown::default()),
        };
        let own = |text: &str| Span::own(text);
        let host = "https://a.test";
        for (of, is) in [
            (
                vec![own(&format!("{host}/invite/null"))],
                vec![own(&format!("{host}/invite/")), id()],
            ),
            (
                vec![own("https://undefined/x")],
                vec![own("https://"), id(), own("/x")],
            ),
            (
                vec![own(&format!("{host}/null")), id(), own("null/undefined/a")],
                vec![
                    own(&format!("{host}/null")),
                    id(),
                    own("null/"),
                    id(),
                    own("/a"),
                ],
            ),
            (
                vec![own(&format!("{host}/nullable"))],
                vec![own(&format!("{host}/nullable"))],
            ),
        ] {
            assert_eq!(without_values(of), is);
        }
    }
}
