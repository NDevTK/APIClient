//! What may stand in a request where no path had a value, for a person who wants to send it: docs/spec/tool-output.md. The best that the run has
//! is taken, in the order of `Why`: what the same key had in another request or a reply, what the page compares the value with, and else a filler
//! that says so. A value that comes later than the record is told behind it.

use crate::fact::{Asks, Fact, Step};
use crate::literals::{Literals, Spelled};
use crate::record::{
    self, Better, Body, Entry, Hole, Kind, Node, Record, Run, Runs, Stands, Value, Why,
};
use crate::structure;
use crate::way::Way;
use renderer_content::code::Compare;
use renderer_content::tree::{List, Node as Syntax, Tree};
use renderer_js::spot::Sort;
use renderer_js::store::{Name, Store};
use renderer_string_domain::Test;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Where a run stands in a request.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum At {
    /// What stands there is no value of the request: its method, or a part of its address before the path.
    Beside,
    /// A segment of the path, behind these.
    Segment(String),
    /// A member of the query, of a form or of JSON, or a header, by its name.
    Member(String),
    /// A file of a form.
    File(String),
    /// The name of a member.
    Name,
}

/// A value of the run, and which request or reply had it.
#[derive(Clone)]
struct Known {
    of: Rc<Vec<Node>>,
    at: usize,
    said: Rc<str>,
}

/// A hole that has no value of the run yet.
struct Open {
    record: u32,
    hole: Hole,
    sort: Option<Sort>,
    is_text: bool,
}

#[derive(Default)]
pub(crate) struct Examples {
    /// The first of each key: see [`keys`].
    known: HashMap<String, Known>,
    open: HashMap<String, Vec<Open>>,
    pub literals: Literals,
    /// The parts of records of which a better one was told.
    told: HashSet<(u32, u32)>,
}

/// A name without what tells `user_id`, `userId` and `user-id` apart.
fn key(name: &str) -> String {
    let all = name.chars().filter(|c| c.is_alphanumeric());
    all.flat_map(char::to_lowercase).collect()
}

/// The text of the runs, or `None` where a part of it is not known.
fn whole(runs: &Runs) -> Option<String> {
    runs.iter().map(|run| run.text.as_deref()).collect()
}

/// The nodes from this one on that are it and what it holds.
fn inside(nodes: &[Node], at: usize) -> &[Node] {
    let depth = nodes[at].depth;
    let behind = nodes[at + 1..].iter();
    let count = behind.take_while(|of| of.depth > depth).count();
    &nodes[at..=at + count]
}

/// The JSON text of a value and its kind, or `None` where a part of it is not known.
fn json(nodes: &[Node], at: usize) -> Option<(Kind, String)> {
    let nodes = inside(nodes, at);
    if let Value::Leaf { kind, runs } = &nodes[0].value {
        return Some(((*kind)?, whole(runs)?));
    }
    let out = record::json(nodes, &mut |run| run.text.clone())?;
    Some((Kind::Json, out))
}

/// What the page's code says of what stands at a place of a function's arguments, of which there are `argument 1` and so on: the name that it has
/// for that, where it was not shortened, and what it takes by default.
pub(crate) struct Parameter {
    pub called: Option<String>,
    pub default: Option<(Kind, String)>,
}

pub(crate) fn parameter(store: &Store, tree: &Tree, function: u32, pointer: &str) -> Parameter {
    let parts = pointer.split('/').skip(1);
    let parts: Vec<String> = parts
        .map(|part| part.replace("~1", "/").replace("~0", "~"))
        .collect();
    let mut called = parts
        .iter()
        .rev()
        .skip_while(|part| part.parse::<u32>().is_ok());
    let called = called.next().filter(|name| !name.starts_with(ARGUMENT));
    let mut called = called.cloned();
    let place = parts
        .first()
        .and_then(|of| of.strip_prefix(ARGUMENT)?.parse::<usize>().ok());
    let all = tree.items(tree.functions[function as usize].parameters);
    let mut at = place.and_then(|place| all.get(place.checked_sub(1)?).copied());
    let mut default = None;
    for next in parts.iter().skip(1).map(Some).chain([None]) {
        let Some(mut of) = at else {
            break;
        };
        default = None;
        if let Syntax::Default { target, value } = tree.node(of) {
            (of, default) = (target, Some(value));
        }
        match (tree.node(of), next) {
            (Syntax::ObjectPattern(all), Some(name)) => {
                at = tree
                    .items(all)
                    .iter()
                    .find_map(|item| match tree.node(*item) {
                        Syntax::Property { key, value, .. } => match tree.node(key) {
                            Syntax::Text(key) if store.text(key).to_string() == *name => {
                                Some(value)
                            }
                            _ => None,
                        },
                        _ => None,
                    });
            }
            (Syntax::Identifier { name, .. }, None) => {
                let name = store.text(name).to_string();
                called = called.or(Some(name).filter(|name| name.len() > 2));
            }
            _ => at = None,
        }
        if at.is_none() {
            default = None;
        }
    }
    let default = default.and_then(|at| {
        Some(match tree.node(at) {
            Syntax::Text(name) => (Kind::Text, store.text(name).to_string()),
            Syntax::Number(of) => (Kind::Number, renderer_js::number::text(of)),
            Syntax::Boolean(of) => (Kind::Truth, of.to_string()),
            Syntax::Array(List { count: 0, .. }) => (Kind::Json, "[]".to_owned()),
            Syntax::Object(List { count: 0, .. }) => (Kind::Json, "{}".to_owned()),
            _ => return None,
        })
    });
    let default = default.filter(|(_, text)| !text.is_empty());
    Parameter { called, default }
}

const ARGUMENT: &str = "argument ";

/// What a path knows of a value that it has not.
#[derive(Clone, Default)]
pub(crate) struct Knows {
    pub sort: Option<Sort>,
    /// What the page compares it with, or takes by default.
    pub asked: Option<(Kind, String, Why)>,
    pub called: Option<String>,
}

/// JSON of a text, a number, or true or false.
fn scalar(json: &str) -> Option<(Kind, String)> {
    let kind = match json {
        "true" | "false" => Kind::Truth,
        json if json.parse::<f64>().is_ok() => Kind::Number,
        json => {
            let units: Vec<u16> = json.encode_utf16().collect();
            let text = String::from_utf16_lossy(&renderer_base::json::text(&units, "")?);
            return (!text.is_empty()).then_some((Kind::Text, text));
        }
    };
    Some((kind, json.to_owned()))
}

/// What the path was asked of the value of this name.
pub(crate) fn knows(way: &Way, name: Name) -> Knows {
    let mut of = Knows::default();
    let is_wide = |sort| matches!(sort, None | Some(Sort::Object));
    let asked = |found: Option<(Kind, String)>| found.map(|(kind, text)| (kind, text, Why::Asked));
    for wanted in way.values.iter().filter(|wanted| wanted.held.name == name) {
        match &wanted.what {
            Asks::Is(sort) if wanted.yes && *sort != Sort::Nothing && is_wide(of.sort) => {
                of.sort = Some(*sort);
            }
            Asks::Compare(compare, Some(with)) => {
                let is_equal = matches!(
                    compare,
                    Compare::Equal
                        | Compare::NotEqual
                        | Compare::StrictEqual
                        | Compare::StrictNotEqual
                );
                let text = match is_equal {
                    true => Some(with.clone()),
                    // A number on that side of it.
                    false => wanted.literal().flatten(),
                };
                let found = text.and_then(|text| scalar(&text.to_string()));
                of.asked = asked(found).or(of.asked);
            }
            _ => {}
        }
    }
    let facts = way.source(name).into_iter().flat_map(|of| of.facts.iter());
    // One about a text that is only a part of what is asked about says nothing of that part alone.
    let is_of_it = |fact: &&Rc<Fact>| matches!(&fact.steps[..], [Step::Of(of)] if *of == name);
    for fact in facts.filter(is_of_it) {
        of.sort = of.sort.or(Some(Sort::Text));
        let found = match &fact.test {
            Test::Equal(text) if !text.is_empty() => Some((Kind::Text, text.to_string())),
            Test::Number { interval, .. } if fact.yes => {
                let all = [interval.low, interval.high];
                let near = [interval.low + 1.0, interval.high - 1.0];
                let is_in = |k: &f64| {
                    let is_low = *k > interval.low || interval.low_in && *k == interval.low;
                    let is_high = *k < interval.high || interval.high_in && *k == interval.high;
                    k.is_finite() && is_low && is_high
                };
                let found = all.into_iter().chain(near).find(is_in);
                found.map(|k| (Kind::Number, renderer_js::number::text(k)))
            }
            _ => None,
        };
        of.asked = asked(found).or(of.asked);
    }
    of
}

/// The words of a name, in lower case.
fn words(name: &str) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    let mut was_small = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            was_small = false;
            all.push(String::new());
            continue;
        }
        if all.is_empty() || was_small && c.is_uppercase() {
            all.push(String::new());
        }
        was_small = !c.is_uppercase();
        let last = all.last_mut().expect("one was put there");
        last.extend(c.to_lowercase());
    }
    all.retain(|word| !word.is_empty());
    all
}

/// A filler, which is nobody's value: by the sort that the page takes it for, and by what a name says that every server's API has.
///
/// The names are a placeholder: they were seen on the six apps of testing/apps.mjs, and on no live site.
fn filler(name: Option<&str>, sort: Option<Sort>, is_text: bool) -> (Kind, String) {
    let is = |kind, text: &str| (kind, text.to_owned());
    let words = name.map(words).unwrap_or_default();
    let last = words.last().map_or("", |word| &word[..]);
    let first = words.first().map_or("", |word| &word[..]);
    let text = match last {
        "id" => "1",
        "url" | "uri" | "href" | "link" | "origin" | "website" => "https://example.com/",
        "email" | "mail" => "name@example.com",
        "date" | "time" | "at" | "timestamp" | "since" | "until" | "datetime" => {
            "2026-01-01T00:00:00Z"
        }
        _ => "text",
    };
    if is_text {
        return is(Kind::Text, text);
    }
    match sort {
        Some(Sort::Text) => return is(Kind::Text, text),
        Some(Sort::Number) => return is(Kind::Number, "1"),
        Some(Sort::Boolean) => return is(Kind::Truth, "true"),
        Some(Sort::List) => return is(Kind::Json, "[]"),
        Some(Sort::Object | Sort::Members) => return is(Kind::Json, "{}"),
        Some(Sort::Nothing) | None => {}
    }
    const NUMBERS: [&str; 11] = [
        "count", "limit", "offset", "page", "size", "total", "index", "number", "skip", "port",
        "order",
    ];
    const TRUTHS: [&str; 12] = [
        "enabled", "disabled", "active", "archived", "pinned", "public", "deleted", "stream",
        "hidden", "required", "force", "visible",
    ];
    const MANY: [&str; 4] = ["ss", "us", "is", "as"];
    if text != "text" {
        is(Kind::Text, text)
    } else if NUMBERS.contains(&last) {
        is(Kind::Number, "1")
    } else if TRUTHS.contains(&last) || matches!(first, "is" | "has" | "can" | "enable" | "allow") {
        is(Kind::Truth, "true")
    } else if [
        "data", "meta", "metadata", "params", "config", "settings", "options",
    ]
    .contains(&last)
    {
        is(Kind::Json, "{}")
    } else if last.ends_with('s') && !MANY.iter().any(|end| last.ends_with(end)) {
        is(Kind::Json, "[]")
    } else {
        is(Kind::Text, text)
    }
}

/// Where each run of a request stands, in the order of [`Record::runs`].
fn places(record: &Record) -> Vec<At> {
    let mut all = vec![At::Beside; record.method.len()];
    let mut before = String::new();
    for run in &record.address {
        let behind_host = before.find("://").map_or(0, |at| at + 3);
        let path = before[behind_host..].find('/').map(|at| behind_host + at);
        all.push(match (before.split_once('?'), path) {
            _ if before.contains('#') => At::Beside,
            (Some((_, query)), _) => {
                let last = query.rsplit('&').next().expect("a last one");
                match last.split_once('=') {
                    Some((name, _)) => At::Member(name.to_owned()),
                    None => At::Name,
                }
            }
            (None, Some(path)) => {
                let last = before.rfind('/').expect("the path has one");
                At::Segment(before[path..=last].to_owned())
            }
            (None, None) => At::Beside,
        });
        before += match (&run.text, run.from.is_empty()) {
            (Some(text), true) => text,
            _ => "{}",
        };
    }
    for (name, runs) in &record.headers {
        all.extend(runs.iter().map(|_| At::Member(name.clone())));
    }
    match &record.body {
        Some(Body::Json { nodes, .. }) => {
            // The names of the containers that are open.
            let mut names: Vec<Option<String>> = Vec::new();
            for node in nodes {
                names.truncate(node.depth as usize);
                let name = node.name.as_ref();
                all.extend(name.iter().flat_map(|of| of.iter()).map(|_| At::Name));
                names.push(name.and_then(whole));
                if let Value::Leaf { runs, .. } = &node.value {
                    let holder = names.iter().rev().flatten().next();
                    let at = holder.map_or(At::Beside, |name| At::Member(name.clone()));
                    all.extend(runs.iter().map(|_| at.clone()));
                }
            }
        }
        Some(Body::Form { entries, .. }) => {
            for Entry {
                name, value, file, ..
            } in entries
            {
                all.extend(name.iter().map(|_| At::Name));
                let name = whole(name).unwrap_or_default();
                let at = match file {
                    Some(_) => At::File(name),
                    None => At::Member(name),
                };
                all.extend(value.iter().map(|_| at.clone()));
                let file = file.iter().flatten();
                all.extend(file.map(|_| At::Name));
            }
        }
        Some(Body::Text { runs, .. }) => all.extend(runs.iter().map(|_| At::Beside)),
        Some(Body::Bytes { .. }) | None => {}
    }
    all
}

/// The path of an address, its unknown parts as `{}`, and the query behind it.
fn path_of(address: &Runs) -> Option<(String, Runs)> {
    let mut path = String::new();
    let mut query: Option<Runs> = None;
    for run in address {
        if let Some(query) = &mut query {
            query.push(run.clone());
            continue;
        }
        match (&run.text, run.from.is_empty()) {
            (Some(text), true) => {
                let (own, behind) = text
                    .split_once('?')
                    .map_or((&text[..], None), |(a, b)| (a, Some(b)));
                path += own;
                query = behind.map(|behind| {
                    let text = Some(behind.to_owned());
                    vec![Run {
                        text,
                        from: Vec::new(),
                    }]
                });
            }
            _ => path += "{}",
        }
    }
    let behind = path.find("://").map_or(0, |at| at + 3);
    let at = path[behind..].find('/')?;
    Some((path[behind + at..].to_owned(), query.unwrap_or_default()))
}

/// Of each run of a member's value the names of the members that stand beside it, and its own: in the query, in a form, or in an object of JSON.
fn beside(record: &Record, query: &Runs) -> HashMap<u32, Rc<[String]>> {
    let mut all = HashMap::new();
    let names = |entries: &[Entry]| -> Rc<[String]> {
        entries.iter().filter_map(|of| whole(&of.name)).collect()
    };
    let mut at = (record.method.len() + record.address.len()) as u32;
    let of_query = names(&structure::fields_of(query));
    if !of_query.is_empty() {
        all.extend((record.method.len() as u32..at).map(|i| (i, of_query.clone())));
    }
    let headers = record.headers.iter().map(|(_, runs)| runs.len() as u32);
    at += headers.sum::<u32>();
    match &record.body {
        Some(Body::Form { entries, .. }) => {
            let of = names(entries);
            all.extend((at..record.runs().len() as u32).map(|i| (i, of.clone())));
        }
        Some(Body::Json { nodes, .. }) => {
            // The nodes right in each container, by its place.
            let mut held: HashMap<usize, Vec<String>> = HashMap::new();
            let mut open: Vec<usize> = Vec::new();
            let mut runs = Vec::new();
            for (i, node) in nodes.iter().enumerate() {
                open.truncate(node.depth as usize);
                let name = node.name.as_ref();
                at += name.map_or(0, |name| name.len() as u32);
                if let (Some(name), Some(holder)) = (name.and_then(whole), open.last()) {
                    held.entry(*holder).or_default().push(name);
                    if let Value::Leaf { runs: of, .. } = &node.value {
                        runs.extend((at..at + of.len() as u32).map(|i| (i, *holder)));
                    }
                }
                if let Value::Leaf { runs: of, .. } = &node.value {
                    at += of.len() as u32;
                }
                open.push(i);
            }
            let held: HashMap<usize, Rc<[String]>> = held
                .into_iter()
                .map(|(at, names)| (at, names.into()))
                .collect();
            all.extend(
                runs.into_iter()
                    .map(|(i, holder)| (i, held[&holder].clone())),
            );
        }
        _ => {}
    }
    all
}

/// Whether a value says something that another request may have in its place.
fn is_value((kind, text): &(Kind, String)) -> bool {
    !matches!(
        text.trim(),
        "" | "undefined" | "null" | "NaN" | "[object Object]"
    ) && *kind != Kind::Null
}

/// Whether the value is of the sort that the page takes it for, and may stand in a text where it is to.
fn fits((kind, text): &(Kind, String), sort: Option<Sort>, is_text: bool) -> bool {
    let is_list = *kind == Kind::Json && text.starts_with('[');
    let is_of = match sort {
        None | Some(Sort::Nothing) => true,
        Some(Sort::Text) => *kind == Kind::Text,
        Some(Sort::Number) => *kind == Kind::Number,
        Some(Sort::Boolean) => *kind == Kind::Truth,
        Some(Sort::Object) => *kind == Kind::Json,
        Some(Sort::List) => is_list,
        Some(Sort::Members) => *kind == Kind::Json && !is_list,
    };
    is_of && !(is_text && *kind == Kind::Json)
}

/// What a request is about, as far as its path says: the last of its segments that names many of a thing, or else the first.
fn noun(path: &str) -> String {
    let mut all = path.split('/').filter(|of| {
        let is_version = of
            .strip_prefix('v')
            .is_some_and(|of| of.parse::<u32>().is_ok());
        !of.is_empty() && !of.contains("{}") && *of != "api" && !is_version
    });
    let is_many = |of: &&str| of.len() > 3 && of.ends_with('s') && !of.ends_with("ss");
    let first = all.clone().next().unwrap_or_default();
    key(all.rfind(is_many).unwrap_or(first))
}

/// Where a value is looked for: by its key at this address, then by its key where a request is about the same.
fn keys(at: &At, called: Option<&str>, path: &str) -> Vec<String> {
    let of = |name: &str| {
        // A name of more than one word says what it is of, as `folder_id` does. One alone, as `name`, says it with what the request is about.
        let about = match words(name).len() {
            0 | 1 => noun(path),
            _ => String::new(),
        };
        let name = key(name);
        [format!("{path} {name}"), format!("{about} {name}")]
    };
    match at {
        At::Member(name) => of(name).into(),
        At::Segment(before) => {
            let mut all = vec![format!("{before} /")];
            // An identifier alone says nothing of what it is one of.
            let called = called.filter(|name| key(name) != "id");
            all.extend(called.into_iter().flat_map(of));
            all
        }
        At::File(_) | At::Beside | At::Name => Vec::new(),
    }
}

impl Examples {
    /// Puts a value to its keys, and gives those that waited for one.
    fn learns(&mut self, all: Vec<String>, of: &Known, better: &mut Vec<Better>) {
        let Some(value) = json(&of.of, of.at).filter(is_value) else {
            return;
        };
        for key in all {
            let left = self.open.remove(&key).unwrap_or_default();
            let (now, left): (Vec<Open>, Vec<Open>) = left.into_iter().partition(|open| {
                let is_text = open.is_text;
                fits(&value, open.sort, is_text)
            });
            if !left.is_empty() {
                self.open.insert(key.clone(), left);
            }
            for open in now {
                if self.told.insert((open.record, open.hole.run)) {
                    better.push(Better {
                        record: open.record,
                        hole: open.hole.with(&value, of.said.clone()),
                    });
                }
            }
            self.known.entry(key).or_insert_with(|| of.clone());
        }
    }

    /// A server answered with this JSON.
    pub fn hears(&mut self, method: &str, address: &str, text: &str) -> Vec<Better> {
        let own = |text: &str| {
            vec![Run {
                text: Some(text.to_owned()),
                from: Vec::new(),
            }]
        };
        let mut better = Vec::new();
        let body = structure::read("application/json".to_owned(), own(text));
        let (Body::Json { nodes, .. }, Some((path, _))) = (body, path_of(&own(address))) else {
            return better;
        };
        // A file says nothing of an API: Airflow's texts for its languages have "Dag ID" under `dagId`.
        if path
            .rsplit('/')
            .next()
            .is_some_and(|last| last.contains('.'))
        {
            return better;
        }
        let said: Rc<str> = format!("the reply to {method} {path}").into();
        let nodes = Rc::new(nodes);
        let known = |at| Known {
            of: nodes.clone(),
            at,
            said: said.clone(),
        };
        let below = format!("{}/ /", path.trim_end_matches('/'));
        for (at, node) in nodes.iter().enumerate() {
            let Some(name) = node.name.as_ref().and_then(whole) else {
                continue;
            };
            // The first that a list at an address names is one at the address behind it.
            let mut all: Vec<String> = keys(&At::Member(name.clone()), None, &path);
            if key(&name) == "id" {
                all.push(below.clone());
            }
            self.learns(all, &known(at), &mut better);
        }
        better
    }

    /// Says of each part of the request that no path had what may stand there, and learns the values that it has: what is better now for parts of
    /// records that were said before. `knows`: what the path knows of a run.
    pub fn says(
        &mut self,
        store: &Store,
        record: &mut Record,
        knows: impl Fn(&Run) -> Knows,
    ) -> Vec<Better> {
        let places = places(record);
        let runs = record.runs();
        debug_assert!(
            places.len() == runs.len(),
            "each part has a place in the request"
        );
        let (path, query) = path_of(&record.address).unwrap_or_default();
        let is_bare = record.are_bare();
        let beside = beside(record, &query);
        let mut holes = Vec::new();
        for (i, (run, at)) in runs.iter().zip(&places).enumerate() {
            if run.text.is_some() {
                continue;
            }
            let mut of = knows(run);
            let is_text = !is_bare[i];
            let mut hole = Hole {
                run: i as u32,
                kind: Kind::Text,
                called: of.called.clone(),
                stands: Stands {
                    text: String::new(),
                    why: Why::Made,
                },
            };
            let keys = keys(at, of.called.as_deref(), &path);
            let known = keys.iter().filter_map(|key| self.known.get(key));
            let known = known.filter_map(|of| Some((json(&of.of, of.at)?, of.said.clone())));
            let known = { known }.find(|(value, _)| fits(value, of.sort, is_text));
            if let Some((value, said)) = known {
                holes.push(hole.with(&value, said));
                continue;
            }
            if let (At::Member(name), Some(beside)) = (at, beside.get(&(i as u32)))
                && of.asked.is_none()
            {
                match self.literals.find(store, name, beside) {
                    Some(Spelled::Value(kind, text, said)) => {
                        of.asked = Some((kind, text, Why::Page(said)));
                    }
                    Some(Spelled::Sort(sort)) => of.sort = of.sort.or(Some(sort)),
                    None => {}
                }
            }
            let asked = of.asked.clone();
            let asked =
                asked.filter(|(kind, text, _)| fits(&(*kind, text.clone()), of.sort, is_text));
            // What has a `/` is no segment of a path.
            let is_segment = matches!(at, At::Segment(_));
            let asked = asked.filter(|(_, text, _)| !is_segment || !text.contains('/'));
            if let Some((kind, text, why)) = asked {
                hole.kind = if is_text { Kind::Text } else { kind };
                hole.stands = Stands { text, why };
            } else {
                let name = match at {
                    At::Member(name) => Some(&name[..]),
                    At::Segment(_) => Some(of.called.as_deref().unwrap_or("id")),
                    _ => of.called.as_deref(),
                };
                let is_first = is_text && *at == At::Beside && i == record.method.len();
                let (kind, text) = match at {
                    At::Beside if i < record.method.len() => (Kind::Text, "POST".to_owned()),
                    At::Beside if is_first => (Kind::Text, "https://example.com".to_owned()),
                    At::Beside if name.is_none() && !is_text => {
                        filler(None, of.sort.or(Some(Sort::Members)), false)
                    }
                    At::Name => (Kind::Text, "name".to_owned()),
                    _ => filler(name, of.sort, is_text),
                };
                (hole.kind, hole.stands.text) = (kind, text);
            }
            for key in keys {
                self.open.entry(key).or_default().push(Open {
                    record: record.number,
                    hole: hole.clone(),
                    sort: of.sort,
                    is_text,
                });
            }
            holes.push(hole);
        }
        record.holes = holes;
        let method = whole(&record.method).unwrap_or_default();
        let said: Rc<str> = format!("{method} {path}").into();
        let mut better = Vec::new();
        self.learns_of(record, &path, &query, &places, &said, &mut better);
        better
    }

    fn learns_of(
        &mut self,
        record: &Record,
        path: &str,
        query: &Runs,
        places: &[At],
        said: &Rc<str>,
        better: &mut Vec<Better>,
    ) {
        let one = |runs: &Runs| {
            let value = Value::Leaf {
                kind: Some(Kind::Text),
                runs: runs.clone(),
            };
            let node = Node {
                depth: 0,
                name: None,
                value,
            };
            Known {
                of: Rc::new(vec![node]),
                at: 0,
                said: said.clone(),
            }
        };
        let behind = record.method.len();
        for (run, at) in record.address.iter().zip(&places[behind..]) {
            if let At::Segment(_) = at
                && !run.from.is_empty()
                && run.text.as_ref().is_some_and(|text| !text.contains('/'))
            {
                self.learns(keys(at, None, path), &one(&vec![run.clone()]), better);
            }
        }
        let mut entries = structure::fields_of(query);
        if let Some(Body::Form { entries: all, .. }) = &record.body {
            entries.extend(all.iter().filter(|of| of.file.is_none()).cloned());
        }
        for entry in entries {
            if let Some(name) = whole(&entry.name) {
                self.learns(
                    keys(&At::Member(name), None, path),
                    &one(&entry.value),
                    better,
                );
            }
        }
        if let Some(Body::Json { nodes, .. }) = &record.body {
            let nodes = Rc::new(nodes.clone());
            for (at, node) in nodes.iter().enumerate() {
                if let Some(name) = node.name.as_ref().and_then(whole) {
                    let of = Known {
                        of: nodes.clone(),
                        at,
                        said: said.clone(),
                    };
                    self.learns(keys(&At::Member(name), None, path), &of, better);
                }
            }
        }
    }
}

impl Hole {
    fn with(&self, (kind, text): &(Kind, String), said: Rc<str>) -> Hole {
        Hole {
            kind: *kind,
            stands: Stands {
                text: text.clone(),
                why: Why::Elsewhere(said.to_string()),
            },
            ..self.clone()
        }
    }
}
