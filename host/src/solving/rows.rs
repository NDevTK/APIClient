//! What a renderer says of a page, as the solver panel's rows. The renderer states facts; what class a record is of, whose part in
//! it an attacker has, and what its address names, is read from them here.

use apiclient_messages::Credentials;
use apiclient_messages::records::{
    self, Bound, Class, Content, Finding, Form, Holds, Key, Offers, Place, Record, Run, SourceOf,
    Step, Tag, Value, Words,
};
use apiclient_view::attack;
use apiclient_view::body::{
    ByteSpan, Composed, Encoding, Leaf, LeafKind, Name, Node, NodeValue, Wire, WireKind,
};
use apiclient_view::endpoint::{Operation, RequestKind};
use apiclient_view::identity::{Identity, Kind};
use apiclient_view::surface::{
    ApiRow, Attacked, AttackerRoots, Body, BodyContent, Construct, Cookies, Domain, Example,
    FindingRow, Header, InputClass, LeftRequest, Location, Param, Provenance, Reached, RecordClass,
    RequestOf, RequestPart, SentHere, SourceInput, UrlAuthority,
};
use apiclient_view::unknown::{How, Read, Span, Stands, Unknown, Why};
use apiclient_zone::{groups, json_fields, operation, sent_body};
use crypto::digest::EvpMd;
use csp::sandbox::Flags;
use fetch_metadata::Destination;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::fit;
use super::questions::{Told, how};
use crate::plain_words;
use crate::site::Site;
use crate::wire_body;

/// The page that is solved, by the zone's record of it.
pub struct Solved<'a> {
    pub address: &'a str,
    /// Its origin, serialized.
    pub partition: &'a str,
    /// See `Page::is_for_own_site`.
    pub is_for_own_site: bool,
    pub reached: Reached,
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

pub fn gap(what: &str, of: &str) -> Construct {
    Construct {
        message: what.to_owned(),
        of: of.to_owned(),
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
            is_opener,
        } => attack::Step::Open {
            address: address.to_string(),
            place: match name {
                None if *is_opener => attack::Place::Opened,
                name => attack::Place::Window(name.as_ref().map(|name| name.to_string())),
            },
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
        Step::Type { on, text } => act(attack::Gesture::Type(Some(text.to_string())), on),
        Step::Choose { on, text } => act(attack::Gesture::Choose(text.to_string()), on),
        Step::Press { on, key } => {
            let key = match key {
                Key::Enter => attack::Key::Enter,
                Key::Space => attack::Key::Space,
            };
            act(attack::Gesture::KeyClick(key), on)
        }
    }
}

/// Whether each address that it opens is one of the web: the page that plays the attack for a person would run another as its own.
fn is_webs(steps: &[Step]) -> bool {
    steps.iter().all(|step| match step {
        Step::Open { address, .. } => {
            url::Url::parse(address, None).is_some_and(|of| matches!(of.scheme(), "http" | "https"))
        }
        _ => true,
    })
}

pub fn attacked(page: &Solved<'_>, run: &records::Attacked) -> Option<Attacked> {
    is_webs(&run.steps).then(|| Attacked {
        through: through(page.address, &run.steps),
        steps: run.steps.iter().map(step).collect(),
        method: run.method.to_string(),
        url: run.address.to_string(),
        body: run.body.as_ref().map(|body| body.to_string()),
        length: run.length,
        cookies: cookies_with(page.address, (&run.address, &run.credentials)),
        reached: page.reached,
    })
}

/// The path of an address, its query with the `?` and its fragment with the `#`.
fn cut(address: &str) -> (&str, &str, &str) {
    let (rest, hash) = address.split_at(address.find('#').unwrap_or(address.len()));
    let (rest, query) = rest.split_at(rest.find('?').unwrap_or(rest.len()));
    let host = rest.find("://").map_or(0, |at| at + 3);
    let path = rest[host..].find('/').map_or(rest.len(), |at| host + at);
    (&rest[path..], query, hash)
}

/// What an attacker has otherwise than the page's own address has it, each source by its name with what they put there. Of a query that is what no
/// parameter of the page's own says.
fn through(page: &str, steps: &[Step]) -> Vec<(String, String)> {
    let (own_path, own_query, own_hash) = cut(page);
    let parameters = |query: &str| -> Vec<String> {
        let all = query.trim_start_matches('?').split('&');
        all.filter(|of| !of.is_empty()).map(str::to_owned).collect()
    };
    let own = parameters(own_query);
    let mut all: Vec<(String, String)> = Vec::new();
    let mut messages = 0;
    let mut says = |source: &str, text: String| all.push((source.to_owned(), text));
    for step in steps {
        match step {
            Step::Open {
                address,
                name,
                referrer,
                ..
            } => {
                let (path, query, hash) = cut(address);
                if path != own_path {
                    says("location.pathname", path.to_owned());
                }
                if query != own_query {
                    let mut others = parameters(query);
                    others.retain(|of| !own.contains(of));
                    says("location.search", format!("?{}", others.join("&")));
                }
                if hash != own_hash {
                    says("location.hash", hash.to_owned());
                }
                let named = name.as_ref().map(|name| ("window.name", name));
                let referred = referrer.as_ref().map(|from| ("document.referrer", from));
                for (source, text) in named.into_iter().chain(referred) {
                    says(source, text.to_string());
                }
            }
            Step::Post { data, .. } => {
                messages += 1;
                says(&format!("message {messages}"), data.to_string());
            }
            Step::Serve {
                method,
                address,
                body,
            } => says(
                &format!("reply 1 to {} {}", &**method, &**address),
                body.to_string(),
            ),
            Step::Click { .. } | Step::Type { .. } | Step::Choose { .. } | Step::Press { .. } => {}
        }
    }
    all
}

/// Fetch §4.6 HTTP-network-or-cache fetch, step 8: the credentials mode decides whether there are any.
fn cookies_with(page: &str, (to, mode): (&str, &Credentials)) -> Cookies {
    let [from, to] = [page, to].map(|address| url::Url::parse(address, None));
    let (Some(from), Some(to)) = (from, to) else {
        return Cookies::None;
    };
    match mode {
        Credentials::Omit => Cookies::None,
        Credentials::SameOrigin if !from.origin().is_same(&to.origin()) => Cookies::None,
        _ if Site::of_url(&from) == Site::of_url(&to) => Cookies::All,
        _ => Cookies::OtherSite,
    }
}

/// None for one of which no page is to be made.
pub fn finding(page: &Solved<'_>, finding: &Finding) -> Option<FindingRow> {
    if !is_webs(&finding.steps) {
        return None;
    }
    let sink = &*finding.sink;
    let names: Vec<&str> = finding.sources.iter().map(|name| &**name).collect();
    let attack = finding.steps.iter().map(step);
    let attack: Vec<attack::Step> = attack.collect();
    let path = page.address.split(['?', '#']).next().unwrap_or_default();
    let mut fields = vec![path.as_bytes(), sink.as_bytes()];
    // The attacker's server is one by whatever scheme the page asks it.
    let names_of: Vec<String> = (names.iter())
        .map(|name| {
            name.replace(
                &format!("http://{ATTACKER}"),
                &format!("https://{ATTACKER}"),
            )
        })
        .collect();
    fields.extend(names_of.iter().map(|name| name.as_bytes()));
    // What of the attack a person looks for in the page's address or its window's name.
    let opened = finding.steps.iter().find_map(|step| match step {
        Step::Open { address, name, .. } => Some(name.as_ref().unwrap_or(address).to_string()),
        _ => None,
    });
    let origin = |address: &str| url::Url::parse(address, None).map(|of| of.origin().to_string());
    let own = origin(page.address);
    let is_elsewhere = finding.steps.iter().any(|step| match step {
        Step::Open { address, .. } => origin(address) != own,
        _ => false,
    });
    let sandbox = Flags::held(finding.sandbox);
    Some(FindingRow {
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
        not_asked: {
            let (path, query, _) = cut(page.address);
            let opened = finding.steps.iter().filter_map(|step| match step {
                Step::Open { address, .. } if finding.not_asked => Some(cut(address)),
                _ => None,
            });
            let (mut paths, mut queries) = (opened.clone(), opened);
            let parts = [
                (paths.any(|of| of.0 != path), RequestPart::Path),
                (queries.any(|of| of.1 != query), RequestPart::Query),
                (page.is_for_own_site, RequestPart::Site),
            ];
            let parts = parts.into_iter().filter(|(is_so, _)| *is_so);
            parts.map(|(_, part)| part).collect()
        },
        is_apart: sandbox.is_alone(),
        is_silent: !sandbox.may_show_dialogs(),
        is_elsewhere,
        attack,
    })
}

/// Whether an attacker sets the source on the path of the record. Of one that was given an answer, a reply or an item nobody has, no attacker
/// leads the page there, whatever they set.
fn is_attackers(record: &Record, source: &SourceOf) -> bool {
    record.given == 0 && matches!(source.class, Class::Attacker | Class::Address)
}

/// The runs of a record that an attacker decides, and not the page's address alone, which whoever sends a person there does: of that a text has all
/// of the query or the fragment, in pieces where it escapes something of it, or who linked here (docs/spec/tool-output.md, what the page sends by
/// default).
struct Chosen<'r> {
    record: &'r Record,
    /// Those that have a source whole, each by its place in memory and the source's number.
    whole: HashSet<(*const Run, u32)>,
}

impl<'r> Chosen<'r> {
    fn of(record: &'r Record) -> Chosen<'r> {
        let mut whole = HashSet::new();
        for runs in record.values() {
            // From where to where the text has each source.
            let mut spans: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
            for place in runs.iter().flat_map(|run| run.from.iter()) {
                let (from, to) = spans.entry(place.source).or_insert((u32::MAX, 0));
                (*from, *to) = ((*from).min(place.from), (*to).max(place.to));
            }
            spans.retain(|source, span| {
                let source = record.sources.get(*source as usize);
                source.is_some_and(|source| is_whole(source, *span))
            });
            for run in runs {
                let its = run.from.iter().map(|place| place.source);
                let its = its.filter(|source| spans.contains_key(source));
                whole.extend(its.map(|source| (std::ptr::from_ref(run), source)));
            }
        }
        Chosen { record, whole }
    }

    fn has(&self, run: &Run, place: &Place) -> bool {
        let source = self.record.sources.get(place.source as usize);
        let is_whole = self
            .whole
            .contains(&(std::ptr::from_ref(run), place.source));
        source.is_some_and(|source| is_attackers(self.record, source)) && !is_whole
    }
}

fn is_whole(source: &SourceOf, (from, to): (u32, u32)) -> bool {
    let is_to_its_end = source.texts.as_ref().map(|of| of.held.length) == Some(to);
    match &*source.name {
        "document.referrer" => true,
        "location.search" | "location.pathname" => from <= 1 && is_to_its_end,
        name => name.starts_with("location.") && from == 0 && is_to_its_end,
    }
}

/// What the parameter of the page's query is called that the place is in, where the source is the query: `a` and `b` in `?a=1&b=2`.
fn parameter_at(source: &SourceOf, place: &Place) -> Option<String> {
    let held = source
        .texts
        .as_ref()
        .filter(|_| &*source.name == "location.search")?;
    let units: Vec<u16> = held.held.begin.encode_utf16().collect();
    let before = units.get(..place.from as usize)?;
    let is_end = |unit: &u16| *unit == u16::from(b'?') || *unit == u16::from(b'&');
    let begin = before.iter().rposition(is_end)? + 1;
    let own = String::from_utf16_lossy(&before[begin..]);
    let (name, _) = own.split_once('=')?;
    (!name.is_empty()).then(|| plain_words::decoded(name))
}

/// The names on the way that a JSON pointer (RFC 6901) goes.
pub fn way(pointer: &str) -> Vec<String> {
    let names = pointer.split('/').skip(1);
    names
        .map(|name| name.replace("~1", "/").replace("~0", "~"))
        .collect()
}

/// The most units of a cookie, its name and its value: Chrome keeps no longer one.
const COOKIE: usize = 4096;

/// The units of a source that is the page's cookies, and none of another.
fn cookies(source: &SourceOf) -> Vec<u16> {
    let held = source.texts.as_ref().map(|of| &of.held);
    let is_it = |of: &&Words| &*source.name == "document.cookie" && of.behind.is_none();
    held.filter(is_it)
        .map_or(Vec::new(), |of| of.begin.encode_utf16().collect())
}

/// The name of the cookie that the place is in, where these units are the page's cookies: RFC 6265 §4.2.1 has a `;` between two.
fn cookie_at(units: &[u16], place: &Place) -> Option<String> {
    let (from, to) = (place.from as usize, place.to as usize);
    if to > units.len() || from > to {
        return None;
    }
    let is_end = |unit: &u16| *unit == u16::from(b';');
    let first = to.saturating_sub(COOKIE + 1);
    let before = units.get(first..from)?;
    let begin = match before.iter().rposition(is_end) {
        Some(at) => first + at + 1,
        None if first == 0 => 0,
        None => return None,
    };
    let pair = String::from_utf16_lossy(&units[begin..to]);
    let (name, value) = pair.split_once('=')?;
    (!value.contains(';')).then(|| name.trim_start().to_owned())
}

/// What a part that is not the page's own was read from.
/// `cookies`: the units of each source that is that.
fn unknown(chosen: &Chosen<'_>, cookies: &[Vec<u16>], run: &Run) -> Option<Unknown> {
    let record = chosen.record;
    if run.from.is_empty() && run.text.is_some() {
        return None;
    }
    let mut of = Unknown::default();
    for place in run.from.iter() {
        let at = place.source as usize;
        let Some(source) = record.sources.get(at) else {
            continue;
        };
        of.add(Read {
            source: source.name.to_string(),
            is_attackers: chosen.has(run, place),
            path: match &place.path {
                Some(path) => way(path),
                None => {
                    let parameter = parameter_at(source, place);
                    let own = parameter.or_else(|| cookie_at(&cookies[at], place));
                    own.into_iter().collect()
                }
            },
            how: how(&place.kept),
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
fn attackers<'r>(chosen: &Chosen<'r>, runs: impl IntoIterator<Item = &'r Run>) -> Vec<String> {
    let record = chosen.record;
    let of = runs.into_iter();
    let of = of.flat_map(|run| run.from.iter().map(move |place| (run, place)));
    let name = |place: &Place| {
        let source = &record.sources[place.source as usize];
        match parameter_at(source, place) {
            Some(parameter) => format!("{}?{parameter}", &*source.name),
            None => source.name.to_string(),
        }
    };
    let names: BTreeSet<String> = of
        .filter(|(run, place)| chosen.has(run, place))
        .map(|(_, place)| name(place))
        .collect();
    names.into_iter().collect()
}

/// The text as one part: the page's own, or what was read from all that its unknown parts were.
fn one(spans: &[Span]) -> Span {
    let unknowns: Vec<&Unknown> = spans.iter().filter_map(|of| of.unknown.as_ref()).collect();
    let text: Option<String> = spans.iter().map(|of| of.text.as_deref()).collect();
    let stands = || {
        let part = |of: &Span| {
            let own = of.text.clone();
            own.or_else(|| Some(of.stands.as_ref()?.text.clone()))
        };
        let why = spans.iter().filter_map(|of| of.stands.as_ref());
        Some(Stands {
            text: spans.iter().map(part).collect::<Option<String>>()?,
            why: why.map(|of| of.why.clone()).max()?,
        })
    };
    Span {
        stands: text.is_none().then(stands).flatten(),
        text,
        unknown: (!unknowns.is_empty()).then(|| Unknown::of(unknowns)),
        called: spans.iter().find_map(|of| of.called.clone()),
        is_optional: spans.iter().any(|of| of.is_optional),
    }
}

/// An address up to its query, and the parameters of that as the page spelled them.
struct Address {
    spans: Vec<Span>,
    params: Vec<Param>,
}

fn address(all: &[Span], provenance: Provenance) -> Address {
    let mut spans = Vec::new();
    // The query cut into its fields.
    let mut query: Option<Vec<Vec<Span>>> = None;
    // An unknown before it may be an address with a query, which one of the page's own `&` goes on with. Where it is seen to hold the `?`, a
    // later one is a part of a value.
    let (mut is_given, mut is_begun) = (false, false);
    for of in all.iter().cloned() {
        if query.is_none() {
            let begins = |unit: char| unit == '?' && !is_begun || unit == '&' && is_given;
            let text = of.text.as_deref().filter(|_| of.unknown.is_none());
            let Some((path, behind)) = text.and_then(|text| text.split_once(begins)) else {
                is_given |= of.unknown.is_some();
                is_begun |= of.text.as_deref().is_some_and(|text| text.contains('?'));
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
                ..Span::default()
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
            ..Span::default()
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
        is_optional: of.is_optional,
        stands: of.stands.map(|of| Stands {
            text: of
                .text
                .split_once('=')
                .map_or(String::new(), |(_, value)| value.to_owned()),
            why: of.why,
        }),
        unknown: of.unknown,
        examples: vec![Example {
            text: value.to_owned(),
            provenance,
        }],
        domain: Domain::default(),
    })
}

/// The weakest constraint that the path had on what an attacker's source holds.
fn input_class(of: &Bound) -> InputClass {
    match of {
        Bound::Nothing => InputClass::Any,
        Bound::Something => InputClass::Domain,
        Bound::Exact => InputClass::Exact,
    }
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

/// The requests that values of it came of the replies to.
fn replies(record: &Record, told: &Told) -> Vec<(String, RequestOf)> {
    let runs = record.runs();
    let read: BTreeSet<u32> = (runs.iter())
        .flat_map(|run| run.from.iter().map(|place| place.source))
        .collect();
    let read = read
        .into_iter()
        .filter_map(|source| record.sources.get(source as usize));
    let of = read.filter_map(|of| {
        let record = of.reply_to?;
        let row = told.row_of(record)?;
        Some((of.name.to_string(), RequestOf { record, row }))
    });
    of.collect()
}

/// `told`: what the paths of its document were asked.
pub fn record(page: &Solved<'_>, record: &Record, asked: Option<&AskedFor>, told: &Told) -> ApiRow {
    let (record, is_cut) = &fit::read(record);
    let chosen = &Chosen::of(record);
    let is_forced = record.given > 0;
    let is_own = record.sources.iter().all(|of| of.is_visits);
    let provenance = match (is_forced, is_own) {
        (true, _) => Provenance::Forced,
        (false, false) => Provenance::Derived,
        (false, true) => Provenance::Observed,
    };
    let mut parts = spans(record).into_iter();
    let mut take = |runs: &[Run]| -> Vec<Span> { parts.by_ref().take(runs.len()).collect() };
    let method = one(&take(&record.method));
    let whole_address = take(&record.address);
    let headers = record.headers.iter().map(|of| Header {
        name: of.name.to_string(),
        value: take(&of.value),
    });
    let headers: Vec<Header> = headers.collect();
    let body_spans: Vec<Span> = parts.collect();
    let mut address = address(&whole_address, provenance);
    if provenance == Provenance::Forced {
        address.spans = without_values(address.spans);
    }
    // One that is not known may be any.
    let is_safe = method.unknown.is_none() && request_headers::method_is_safe(&method.spelled());
    let body = record
        .body
        .as_ref()
        .map(|body| read_body(record, body, &body_spans));
    let runs = record.runs();
    let body_runs = &runs[runs.len() - body_spans.len()..];
    let in_headers = record.headers.iter().filter_map(|of| {
        let names = attackers(chosen, of.value.iter());
        (!names.is_empty()).then(|| (of.name.to_string(), names))
    });
    let roots = AttackerRoots {
        address: attackers(chosen, record.address.iter()),
        headers: in_headers.collect(),
        body: attackers(chosen, body_runs.iter().copied()),
    };
    let is_reached =
        !(roots.address.is_empty() && roots.headers.is_empty() && roots.body.is_empty());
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
    let alike = record.alike.to_be_bytes();
    let mut fields: Vec<&[u8]> = vec![&alike];
    // Another example of a record is known by its texts too.
    let texts: Vec<&[u8]> = runs
        .iter()
        .filter(|run| record.example_of.is_some() && !run.from.is_empty())
        .map(|run| run.text.as_deref().unwrap_or_default().as_bytes())
        .collect();
    fields.extend(texts);
    let kind = match asked {
        Some(asked) if asked.is_prefetch => RequestKind::Asset,
        Some(asked)
            if matches!(
                asked.destination,
                Destination::Frame | Destination::Document
            ) =>
        {
            match record.body {
                Some(_) => RequestKind::Call,
                None => RequestKind::Page,
            }
        }
        Some(asked) if asked.destination != Destination::None => RequestKind::Asset,
        _ if record.is_page => RequestKind::Page,
        _ => RequestKind::Call,
    };
    let mut row = ApiRow {
        partition: page.partition.to_owned(),
        identity: identity(Kind::Endpoint, &fields),
        kind,
        method,
        address: address.spans,
        resolved: resolved.map(|url| url.as_str().to_owned()),
        operations,
        operations_by_example: body_spans.iter().any(|of| of.unknown.is_some()),
        provenance,
        made_up: record.made_up.iter().map(|of| of.to_string()).collect(),
        uncalled: record.uncalled.as_ref().map(|of| of.to_string()),
        is_cut: *is_cut,
        written: record.written.iter().map(|of| of.to_string()).collect(),
        strays: record.sources.iter().filter(|of| !of.is_visits).count() as u32 + record.given,
        asked: told.trail(record.needs),
        made: None,
        replies: replies(record, told),
        door: match asked.map(|asked| asked.destination) {
            Some(Destination::None) | None => "fetch".to_owned(),
            Some(destination) => destination.name().to_owned(),
        },
        is_default: false,
        is_persons: false,
        is_reachable: false,
        attacker: is_reached.then_some(roots),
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
        safe_method: is_safe,
        input_class: Some(
            (record.sources.iter().filter(|of| is_attackers(record, of)))
                .map(|of| SourceInput {
                    source: of.name.to_string(),
                    class: input_class(&of.bound),
                })
                .collect(),
        ),
        params: address.params,
        headers,
        body,
        sent_here: SentHere::default(),
        sightings: 1,
        attacked: None,
    };
    offers(record, &mut row);
    if row.kind == RequestKind::Call && !groups::is_determined(&row) {
        row.kind = RequestKind::Undetermined;
    }
    row
}

/// Has each value that a person gives a control say what that offers.
fn offers(record: &Record, row: &mut ApiRow) {
    let of = |unknown: Option<&Unknown>| {
        let [read] = &unknown?.reads[..] else {
            return None;
        };
        let is_it = |of: &&SourceOf| *of.name == *read.source;
        let offers = record.sources.iter().find(is_it)?.offers.as_ref();
        offers.filter(|_| read.how != How::Made && read.path.is_empty())
    };
    let put = |domain: &mut Domain, offers: &Offers| {
        let options = offers.options.iter();
        let options = options.map(|of| (of.value.to_string(), of.label.to_string()));
        (domain.options, domain.is_free) = (options.collect(), offers.is_free);
    };
    for param in &mut row.params {
        if let Some(offers) = of(param.unknown.as_ref()) {
            put(&mut param.domain, offers);
        }
    }
    let Some(BodyContent::Composed(composed)) = row.body.as_mut().map(|of| &mut of.content) else {
        return;
    };
    for node in &mut composed.nodes {
        if let NodeValue::Leaf(leaf) = &mut node.value
            && let [span] = &leaf.spans[..]
            && let Some(offers) = of(span.unknown.as_ref())
        {
            put(&mut leaf.domain, offers);
        }
    }
}

/// Its runs by their numbers, those that no path had with what may stand there.
fn spans(record: &Record) -> Vec<Span> {
    let cookies: Vec<Vec<u16>> = record.sources.iter().map(cookies).collect();
    let chosen = Chosen::of(record);
    let mut holes = record.holes.iter().peekable();
    let span = |(i, run): (u32, &Run)| {
        while holes.next_if(|of| of.run < i).is_some() {}
        let hole = holes.next_if(|of| of.run == i && run.text.is_none());
        Span {
            text: run.text.as_ref().map(|text| text.to_string()),
            unknown: unknown(&chosen, &cookies, run),
            is_optional: hole.is_some_and(|of| of.optional),
            called: hole.and_then(|of| of.called.as_ref().map(|name| name.to_string())),
            stands: hole.map(|of| Stands {
                text: of.text.to_string(),
                why: match &of.why {
                    records::Why::Elsewhere { said } => Why::Elsewhere(said.to_string()),
                    records::Why::Asked => Why::Asked,
                    records::Why::Page { said } => Why::Page(said.to_string()),
                    records::Why::Server { list } => {
                        Why::Server(list.as_ref().map(|list| list.to_string()))
                    }
                    records::Why::Made => Why::Made,
                },
            }),
        }
    };
    (0..).zip(record.runs()).map(span).collect()
}

fn leaf_kind(of: &records::Kind) -> LeafKind {
    match of {
        records::Kind::Text => LeafKind::String,
        records::Kind::Number => LeafKind::Number,
        records::Kind::Truth => LeafKind::Boolean,
        records::Kind::Null => LeafKind::Null,
        records::Kind::Json => LeafKind::Json,
    }
}

/// The structure of a body, of whose runs these are the parts.
fn read_body(record: &Record, body: &Content, parts: &[Span]) -> Body {
    let first = record.runs().len() - parts.len();
    let kind_at = |at: usize| {
        let of = record.holes.binary_search_by_key(&at, |of| of.run as usize);
        of.ok().map(|of| leaf_kind(&record.holes[of].kind))
    };
    let mut at = 0;
    let mut take = |runs: &[Run]| {
        at += runs.len();
        (first + at - runs.len(), parts[at - runs.len()..at].to_vec())
    };
    let node = |depth: usize, name: Option<Name>, value: NodeValue| Node {
        depth,
        name,
        wire: None,
        member: None,
        packed: Vec::new(),
        may_be_text: None,
        value,
        is_open: false,
        submitter: false,
        filename: None,
        content_type: None,
    };
    let leaf = |kind, example_kind, spans| {
        NodeValue::Leaf(Box::new(Leaf {
            kind,
            example_kind,
            spans,
            domain: Domain::default(),
            others: Vec::new(),
        }))
    };
    let named = |(_, spans): (usize, Vec<Span>)| {
        let is_own = spans.iter().all(|of| of.unknown.is_none());
        Name {
            text: spans.iter().filter_map(|of| of.text.as_deref()).collect(),
            spans: if is_own { Vec::new() } else { spans },
        }
    };
    let bytes = |spans: Vec<Span>| {
        let span = |of: Span| {
            // Each unit of what is known is a byte.
            let known = of
                .text
                .as_deref()
                .map(|of| of.chars().map(|c| c as u8).collect::<Vec<u8>>());
            ByteSpan {
                length: known.as_ref().map_or(0, |of| of.len() as u64),
                bytes: known,
                unknown: of.unknown,
                domain: Domain::default(),
            }
        };
        spans.into_iter().map(span).collect::<Vec<_>>()
    };
    let (kind, encoding, nodes) = match body {
        Content::Text { kind, runs } => {
            return sent_body::read(
                Some(&**kind).filter(|of| !of.is_empty()),
                whole(runs).as_bytes(),
            );
        }
        Content::Bytes { .. } => return sent_body::read(None, b"\0"),
        Content::Json { kind, nodes } => {
            let nodes = nodes.iter().map(|of| {
                let name = of.name.as_ref().map(|name| named(take(name)));
                let value = match &of.value {
                    Value::Object { count, .. } => NodeValue::Object(*count as usize),
                    Value::List { count } => NodeValue::Array(*count as usize),
                    Value::Leaf { kind, runs } => {
                        let (at, spans) = take(runs);
                        match kind {
                            Some(kind) => leaf(leaf_kind(kind), None, spans),
                            None => leaf(LeafKind::Unknown, kind_at(at), spans),
                        }
                    }
                };
                Node {
                    is_open: matches!(of.value, Value::Object { open: true, .. }),
                    ..node(of.depth as usize, name, value)
                }
            });
            (kind, Encoding::Json, nodes.collect())
        }
        Content::Form { kind, entries } => {
            let whole = node(0, None, NodeValue::Fields(entries.len()));
            let entries = entries.iter().map(|of| {
                let name = named(take(&of.name));
                let (_, value) = take(&of.value);
                let file = of.file.as_ref().map(|name| named(take(name)).text);
                let kind = match file {
                    Some(_) => LeafKind::File,
                    None => LeafKind::String,
                };
                Node {
                    filename: file,
                    content_type: of.kind.as_ref().map(|of| of.to_string()),
                    ..node(1, Some(name), leaf(kind, None, value))
                }
            });
            let nodes = std::iter::once(whole).chain(entries).collect();
            let encoding = match kind.starts_with("multipart/") {
                true => Encoding::Multipart,
                false => Encoding::Form,
            };
            (kind, encoding, nodes)
        }
        Content::Wire { kind, form, fields } => {
            let encoding = match form {
                Form::Protobuf => Encoding::Protobuf,
                Form::Grpc => Encoding::Grpc,
                Form::GrpcText => Encoding::GrpcText,
            };
            let fields = fields.iter().map(|of| {
                let wire = match of.tag {
                    Tag::Whole => None,
                    Tag::Frame { flags } => Some(Wire::Frame { flags: flags as u8 }),
                    Tag::Field { number, wire } => Some(Wire::Field {
                        number,
                        kind: match wire {
                            records::Wire::Varint => WireKind::Varint,
                            records::Wire::I64 => WireKind::I64,
                            records::Wire::Len => WireKind::Len,
                            records::Wire::Group => WireKind::Group,
                            records::Wire::I32 => WireKind::I32,
                        },
                    }),
                };
                let value = match &of.value {
                    Holds::Message { count } => NodeValue::Message(*count as usize),
                    Holds::Frames { count } => NodeValue::Frames(*count as usize),
                    Holds::Leaf { kind, runs } => leaf(leaf_kind(kind), None, take(runs).1),
                    Holds::Bytes { runs } => NodeValue::Bytes(bytes(take(runs).1)),
                };
                Node {
                    wire,
                    member: of.name.as_ref().map(|of| of.to_string()),
                    ..node(of.depth as usize, None, value)
                }
            });
            (
                kind,
                encoding,
                fields.map(wire_body::with_readings).collect(),
            )
        }
    };
    let mut body = Body {
        mime: Some(kind.to_string()).filter(|of| !of.is_empty()),
        content: BodyContent::Composed(Composed { encoding, nodes }),
    };
    json_fields::read(&mut body);
    body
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
    use apiclient_messages::records::{Kept, TextsOf};
    use apiclient_messages::{List, Str};

    /// RFC 6265bis §5.2: whose site a request goes to is asked beside the page's own, and Fetch's credentials mode before that.
    /// Of the query it is what the page's own has not, and of the rest what stands there.
    #[test]
    fn what_an_attacker_put_where() {
        let open = |address: &str, name: Option<&str>| Step::Open {
            address: Str::new(address).unwrap(),
            name: name.map(|name| Str::new(name).unwrap()),
            referrer: None,
            is_opener: false,
        };
        let page = "https://a.test/x?lang=en";
        let of = |steps: &[Step]| -> Vec<String> {
            let all = through(page, steps).into_iter();
            all.map(|(source, text)| format!("{source}: {text}"))
                .collect()
        };
        let query = open("https://a.test/x?lang=en&action=delete#top", None);
        assert_eq!(
            of(&[query]),
            ["location.search: ?action=delete", "location.hash: #top"]
        );
        assert_eq!(
            of(&[open("https://a.test/y/z?lang=en", None)]),
            ["location.pathname: /y/z"]
        );
        let post = Step::Post {
            data: Str::new("7").unwrap(),
            from: Str::new("https://attacker.test").unwrap(),
        };
        assert_eq!(
            of(&[open(page, Some("n")), post]),
            ["window.name: n", "message 1: 7"]
        );
    }

    #[test]
    fn a_request_says_which_cookies_it_has() {
        let page = "https://app.a.test/x";
        for (address, credentials, cookies) in [
            (
                "https://app.a.test/y",
                Credentials::SameOrigin,
                Cookies::All,
            ),
            ("https://app.a.test/y", Credentials::Omit, Cookies::None),
            (
                "https://api.a.test/y",
                Credentials::SameOrigin,
                Cookies::None,
            ),
            ("https://api.a.test/y", Credentials::Include, Cookies::All),
            ("https://b.test/y", Credentials::Include, Cookies::OtherSite),
        ] {
            assert_eq!(
                cookies_with(page, (address, &credentials)),
                cookies,
                "{address}"
            );
        }
    }

    #[test]
    fn a_part_of_the_cookies_has_its_cookies_name() {
        let held = "a=1; xsrf=tok=41; b=2";
        let words = || Words {
            begin: Str::new(held).unwrap(),
            length: held.len() as u32,
            behind: None,
        };
        let source = SourceOf {
            name: Str::new("document.cookie").unwrap(),
            class: Class::Other,
            is_visits: true,
            texts: Some(TextsOf {
                visit: words(),
                held: words(),
            }),
            bound: Bound::Nothing,
            reply_to: None,
            offers: None,
        };
        let of = |text: &str| {
            let from = held.find(text).unwrap() as u32;
            let place = Place {
                source: 0,
                from,
                to: from + text.len() as u32,
                kept: Kept::Same,
                path: None,
            };
            cookie_at(&cookies(&source), &place)
        };
        assert_eq!(of("tok=41").as_deref(), Some("xsrf"));
        assert_eq!(of("1").as_deref(), Some("a"));
        assert_eq!(of("41; b=2"), None);
        assert_eq!(of(held), None);
    }

    #[test]
    fn a_query_goes_on_behind_an_address_that_was_given() {
        let given = |text: Option<&str>| Span {
            text: text.map(str::to_owned),
            unknown: Some(Unknown::default()),
            ..Span::default()
        };
        let of = |all: &[Span]| {
            let of = address(all, Provenance::Forced);
            let names = of.params.iter().map(|param| param.name.clone());
            (of.spans.len(), names.collect::<Vec<_>>())
        };
        let behind = Span::own("&callback=a&t=1");
        let of_both = vec!["callback".to_owned(), "t".to_owned()];
        assert_eq!(
            of(&[Span::own("/show"), given(None), behind.clone()]),
            (2, of_both.clone())
        );
        let own = [given(Some("/show?id=3")), Span::own("?/"), behind.clone()];
        assert_eq!(of(&own), (2, of_both));
        assert_eq!(of(&[Span::own("/a&b/c"), given(None)]), (2, vec![]));
    }

    /// docs/spec/tool-output.md: what only a forced path sends is no security fact, as what stands behind an item that was made up.
    #[test]
    fn nobody_shapes_what_a_forced_path_sends() {
        let run = |text: &str, from: Vec<Place>| Run {
            text: Some(Str::new(text).unwrap()),
            from: List::new(from).unwrap(),
        };
        let place = Place {
            source: 0,
            from: 0,
            to: 3,
            kept: Kept::Same,
            path: None,
        };
        let one = |run: Run| List::new(vec![run]).unwrap();
        let record_of = |given: u32| Record {
            number: 0,
            alike: 0,
            example_of: None,
            asked: None,
            sources: List::new(vec![SourceOf {
                name: Str::new("location.hash").unwrap(),
                class: Class::Attacker,
                is_visits: false,
                texts: None,
                bound: Bound::Nothing,
                reply_to: None,
                offers: None,
            }])
            .unwrap(),
            method: one(run("POST", vec![])),
            address: List::new(vec![
                run("https://a.test/", vec![]),
                run("#ab", vec![place.clone()]),
            ])
            .unwrap(),
            headers: List::new(vec![]).unwrap(),
            body: None,
            is_page: false,
            written: List::new(vec![]).unwrap(),
            holes: List::new(vec![]).unwrap(),
            at: None,
            needs: None,
            given,
            unexplained: given,
            assumed: List::new(vec![]).unwrap(),
            made_up: List::new(vec![]).unwrap(),
            uncalled: None,
        };
        let page = Solved {
            address: "https://a.test/",
            partition: "https://a.test",
            is_for_own_site: false,
            reached: Reached::default(),
        };
        let of = |given| {
            let row = record(&page, &record_of(given), None, &Told::default());
            let part = row.address.last().and_then(|part| part.unknown.clone());
            let is_marked = part.expect("it was read").is_attackers();
            (
                row.attacker.is_some(),
                is_marked,
                row.input_class.unwrap().len(),
            )
        };
        assert_eq!(of(0), (true, true, 1));
        assert_eq!(of(1), (false, false, 0));
        // All of it in the pieces that an escape makes is the page's address, and one of them is theirs.
        let held = || Words {
            begin: Str::new("#a\\b").unwrap(),
            length: 4,
            behind: None,
        };
        let is_theirs = |pieces: &[(u32, u32)]| {
            let mut record = record_of(0);
            let mut source = record.sources[0].clone();
            source.texts = Some(TextsOf {
                visit: held(),
                held: held(),
            });
            record.sources = List::new(vec![source]).unwrap();
            let piece = |(from, to): &(u32, u32)| {
                let place = Place {
                    from: *from,
                    to: *to,
                    ..place.clone()
                };
                [run("x", vec![place]), run("%5C", vec![])]
            };
            record.address = List::new(pieces.iter().flat_map(piece).collect()).unwrap();
            !attackers(&Chosen::of(&record), record.address.iter()).is_empty()
        };
        assert!(!is_theirs(&[(0, 2), (3, 4)]));
        assert!(is_theirs(&[(1, 2), (3, 4)]));
        assert!(is_theirs(&[(0, 2)]));
    }

    fn finding_at(page: &str, address: &str, is_for_own_site: bool) -> Option<FindingRow> {
        let of = Finding {
            sink: Str::new("innerHTML").unwrap(),
            sources: List::new(vec![]).unwrap(),
            steps: List::new(vec![Step::Open {
                address: Str::new(address).unwrap(),
                name: None,
                referrer: None,
                is_opener: false,
            }])
            .unwrap(),
            request: None,
            not_asked: true,
            sandbox: 0,
        };
        let page = Solved {
            address: page,
            partition: "https://a.test",
            is_for_own_site,
            reached: Reached::default(),
        };
        finding(&page, &of)
    }

    #[test]
    fn no_other_sites_address_is_there_to_open() {
        let is_offered = |page: &str, address: &str| {
            let of = finding_at(page, address, false).expect("it opens a page of the web");
            crate::poc_steps::address_to_open(&of).is_some()
        };
        assert!(is_offered("https://a.test/x", "https://a.test/y?z#w"));
        for other in ["https://b.test/pay?to=me", "http://a.test/x"] {
            assert!(!is_offered("https://a.test/x", other), "{other}");
        }
        assert!(!is_offered("about:srcdoc", "https://a.test/x"));
    }

    /// The page that a person hosts for a finding gives the address to `window.open`.
    #[test]
    fn a_finding_opens_a_page_of_the_web() {
        for other in [
            "javascript:alert(1)",
            " JavaScript:x",
            "data:,x",
            "about:blank",
            "x",
            "",
        ] {
            assert_eq!(
                finding_at("https://a.test/x", other, false),
                None,
                "{other}"
            );
        }
    }

    /// The solver runs the document that the visit got. Whether an attacker's link gets the same is not known where the visit was asked for
    /// with more.
    #[test]
    fn what_only_the_sites_own_request_has_is_said_of_a_finding() {
        let of = |is_for_own_site| {
            let row = finding_at("https://a.test/x", "https://a.test/x#y", is_for_own_site);
            crate::plain_words::not_asked(&row?.not_asked)
        };
        assert_eq!(of(false), None);
        let other = finding_at("https://a.test/x?a", "https://a.test/y?b#c", false);
        let differ = other.expect("it opens a page of the web").not_asked;
        assert_eq!(differ, [RequestPart::Path, RequestPart::Query]);
        assert!(of(true).unwrap().contains("comes from another site"));
    }

    #[test]
    fn the_text_of_no_value_is_no_segment() {
        let id = || Span {
            text: None,
            unknown: Some(Unknown::default()),
            ..Span::default()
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
