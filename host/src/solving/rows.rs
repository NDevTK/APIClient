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
    Class, Content, Finding, Key, Need, Record, Run, SourceOf, Step, What,
};
use apiclient_view::attack;
use apiclient_view::body::Span;
use apiclient_view::endpoint::{Operation, RequestKind};
use apiclient_view::identity::{Identity, Kind};
use apiclient_view::surface::{
    AddressRoot, ApiRow, AttackerPart, AttackerRoots, Construct, Domain, Example, FindingRow,
    Header, InputClass, LeftRequest, Param, PartKind, Provenance, RecordClass, RequestPart, Root,
    Segment, SentHere, SourceInput, UrlAuthority,
};
use apiclient_zone::egress_policy::method_is_safe;
use apiclient_zone::{operation, sent_body};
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
        source: names.join(" and "),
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
        attack,
    }
}

fn is_attackers(source: &SourceOf) -> bool {
    source.class != Class::Other
}

/// The sources of a part of a text.
fn sources<'r>(record: &'r Record, run: &Run) -> Vec<&'r SourceOf> {
    let places = run.from.iter();
    places
        .filter_map(|place| record.sources.get(place.source as usize))
        .collect()
}

/// What a part that is not the page's own is called: the member of the reply that it was read from, or its source.
fn label(record: &Record, run: &Run) -> String {
    let names = run.from.iter().filter_map(|place| {
        let member = place.path.as_ref().and_then(|path| {
            let last = path.rsplit('/').next()?;
            (!last.is_empty()).then(|| last.replace("~1", "/").replace("~0", "~"))
        });
        let source = record.sources.get(place.source as usize);
        member.or_else(|| source.map(|source| source.name.to_string()))
    });
    let mut names: Vec<String> = names.collect();
    names.dedup();
    if names.is_empty() {
        return "unknown".to_owned();
    }
    names.join(" and ")
}

fn root(record: &Record, run: &Run) -> Root {
    let of = sources(record, run);
    let named = |of: &[&SourceOf]| {
        let names: BTreeSet<&str> = of.iter().map(|source| &*source.name).collect();
        names.into_iter().collect::<Vec<_>>().join(" and ")
    };
    let attackers: Vec<&SourceOf> = of.iter().copied().filter(|of| is_attackers(of)).collect();
    match (run.from.is_empty(), attackers.is_empty(), of.is_empty()) {
        (true, ..) if run.text.is_some() => Root::Literal,
        (_, false, _) => Root::Attacker(named(&attackers)),
        (_, _, false) => Root::Other(named(&of)),
        _ => Root::Unsourced,
    }
}

fn example(run: &Run) -> &str {
    run.text.as_deref().unwrap_or_default()
}

fn whole(runs: &[Run]) -> String {
    runs.iter().map(example).collect()
}

/// The names of the attacker's sources of a text's parts, joined, or none.
fn attackers(record: &Record, runs: &[Run]) -> Option<String> {
    let of = runs.iter().filter_map(|run| match root(record, run) {
        Root::Attacker(name) => Some(name),
        _ => None,
    });
    let names: BTreeSet<String> = of.collect();
    (!names.is_empty()).then(|| names.into_iter().collect::<Vec<_>>().join(" and "))
}

/// An address up to its query, with each unknown part's label in braces, as the panel's row has it, and its parameters: those of
/// the query as the page spelled them.
struct Address {
    text: String,
    spans: Vec<Segment>,
    params: Vec<Param>,
}

fn address(record: &Record, provenance: Provenance) -> Address {
    let mut of = Address {
        text: String::new(),
        spans: Vec::new(),
        params: Vec::new(),
    };
    // The query cut into its fields, each with whether an unknown stands in its value.
    let mut query: Option<Vec<(String, bool)>> = None;
    // An unknown that holds the `?` says no more of what is behind it: all of the address stands as it is.
    let mut is_whole = false;
    for run in record.address.iter() {
        let root = root(record, run);
        let is_unknown = root != Root::Literal;
        let mut rest = example(run);
        if query.is_none() {
            let (path, behind) = match rest.split_once('?') {
                Some((path, behind)) if !is_whole && !is_unknown => (path, Some(behind)),
                Some(_) => {
                    is_whole = true;
                    (rest, None)
                }
                None => (rest, None),
            };
            let shown = match is_unknown {
                true => format!("{{{}}}", label(record, run)),
                false => path.to_owned(),
            };
            if is_unknown {
                let name = label(record, run);
                if !of.params.iter().any(|param| param.name == name) {
                    of.params.push(param(name, "path", path, true, provenance));
                }
            }
            of.text.push_str(&shown);
            of.spans.push(Segment {
                text: shown,
                provenance,
                root,
            });
            let Some(behind) = behind else { continue };
            query = Some(vec![(String::new(), false)]);
            rest = behind;
        }
        let fields = query.as_mut().expect("it begins above");
        let (text, is_last) = match rest.split_once('#') {
            Some((text, _)) => (text, true),
            None => (rest, false),
        };
        for (k, part) in text.split('&').enumerate() {
            if k > 0 {
                fields.push((String::new(), false));
            }
            let field = fields.last_mut().expect("a query has a field");
            field.0.push_str(part);
            field.1 |= is_unknown;
        }
        if is_last {
            break;
        }
    }
    for (field, is_unknown) in query.unwrap_or_default() {
        let (name, value) = field.split_once('=').unwrap_or((&field, ""));
        if !name.is_empty() {
            let new = param(name.to_owned(), "query", value, is_unknown, provenance);
            of.params.push(new);
        }
    }
    of
}

fn param(
    name: String,
    location: &str,
    example: &str,
    is_unknown: bool,
    provenance: Provenance,
) -> Param {
    Param {
        name,
        location: location.to_owned(),
        value_class: if is_unknown { "unknown" } else { "concrete" }.to_owned(),
        examples: vec![Example {
            text: example.to_owned(),
            provenance,
        }],
        domain: Domain::default(),
    }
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
    let address = address(record, provenance);
    let is_known = |runs: &[Run]| {
        runs.iter()
            .all(|run| run.from.is_empty() && run.text.is_some())
    };
    let method = match is_known(&record.method) {
        true => whole(&record.method),
        false => format!("{{{}}}", label(record, &record.method[0])),
    };
    let headers = record.headers.iter().map(|of| Header {
        name: of.name.to_string(),
        value: of.value.iter().map(|run| span(record, run)).collect(),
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
    let body_roots: BTreeSet<String> = body_runs
        .iter()
        .filter_map(|run| attackers(record, std::slice::from_ref(run)))
        .collect();
    let roots = AttackerRoots {
        address: attackers(record, &record.address),
        headers: record
            .headers
            .iter()
            .filter_map(|of| Some((of.name.to_string(), attackers(record, &of.value)?)))
            .collect(),
        body: body_roots.into_iter().collect(),
        victim_act: false,
    };
    let is_shaped = roots.address.is_some() || !roots.headers.is_empty() || !roots.body.is_empty();
    // It is sent only where an attacker's source holds another text than on the visit, and nothing else had to be given.
    let of_attacker = |of: &SourceOf| is_attackers(of) && !of.is_visits;
    let is_attackers_alone = record
        .sources
        .iter()
        .all(|of| of.is_visits || is_attackers(of));
    let is_triggered = !is_shaped
        && !is_forced
        && is_attackers_alone
        && !method_is_safe(&method)
        && record.sources.iter().any(of_attacker);
    let part = match (is_shaped, is_triggered, is_own && !is_forced) {
        (true, ..) => PartKind::Shaped,
        (_, true, _) => PartKind::Triggered,
        (_, _, true) => PartKind::Opened,
        _ => PartKind::None,
    };
    let operations = operations(body.as_ref(), &address.params);
    let first = record.address.first();
    let first = first.filter(|run| run.from.is_empty()).map(example);
    let resolved = first.and_then(|of| url::Url::parse(of, None));
    let is_same = resolved
        .as_ref()
        .map(|url| url.origin().to_string() == page.partition);
    let place = |run: &Run| match root(record, run) {
        Root::Literal => example(run).to_owned(),
        _ => format!("\0{}", label(record, run)),
    };
    let shape: String = record.address.iter().map(place).collect();
    let body_shape: String = body_runs.iter().map(|run| place(run)).collect();
    let mut names: Vec<&[u8]> = record.headers.iter().map(|of| of.name.as_bytes()).collect();
    names.sort_unstable();
    let mut fields: Vec<&[u8]> = vec![method.as_bytes(), shape.as_bytes(), body_shape.as_bytes()];
    fields.extend(names);
    let is_attacked = is_shaped || is_triggered;
    ApiRow {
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
            _ if resolved.is_none() => RequestKind::Undetermined,
            _ => RequestKind::Call,
        },
        method: method.clone(),
        address: address.text,
        address_root: match address.spans.iter().any(|of| of.root != Root::Literal) {
            false => AddressRoot::Concrete,
            true => AddressRoot::Sources(
                record
                    .address
                    .iter()
                    .filter(|run| !run.from.is_empty())
                    .map(|run| label(record, run))
                    .collect::<Vec<_>>()
                    .join(" and "),
            ),
        },
        address_spans: address.spans,
        resolved: resolved.map(|url| url.as_str().to_owned()),
        operations,
        operations_by_example: !is_known(&body_runs.iter().copied().cloned().collect::<Vec<_>>()),
        provenance,
        door: match asked.map(|asked| asked.destination) {
            Some(Destination::None) | None => "fetch".to_owned(),
            Some(destination) => destination.name().to_owned(),
        },
        address_class: if is_known(&record.address) {
            "concrete"
        } else {
            "concolic"
        }
        .to_owned(),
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
        safe_method: method_is_safe(&method),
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
    }
}

fn span(record: &Record, run: &Run) -> Span {
    let unknown = match root(record, run) {
        Root::Literal => None,
        root => Some(apiclient_view::body::Unknown {
            root,
            shape: format!("{{{}}}", label(record, run)),
        }),
    };
    Span {
        text: run.text.as_ref().map(|text| text.to_string()),
        unknown,
    }
}

fn operations(body: Option<&apiclient_view::surface::Body>, params: &[Param]) -> Vec<Operation> {
    let composed = body.and_then(|body| match &body.content {
        apiclient_view::surface::BodyContent::Composed(composed) => Some(composed),
        apiclient_view::surface::BodyContent::Sent(_) => None,
    });
    let query = params.iter().filter(|param| param.location == "query");
    let query: Vec<(&str, &str)> = query
        .map(|param| (&param.name[..], &param.examples[0].text[..]))
        .collect();
    let stated = operation::of(composed, &query).into_iter();
    stated.map(|stated| stated.operation).collect()
}
