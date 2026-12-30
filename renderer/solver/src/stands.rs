//! What may stand in a request where no path had a value, for a person who wants to send it: docs/spec/tool-output.md. The best that the run has
//! is taken, in the order of `Why`: what the same key had in another request or a reply, what the page compares the value with, and else a filler
//! that says so. A value that comes later than the record is told behind it.

use crate::callers::{Callers, Calls};
use crate::fact::{Asks, Fact, Step, Wanted};
use crate::filled::{self, Bases};
use crate::graphql;
use crate::opened::{self, Was};
use crate::record::{
    self, Better, Body, Entry, Hole, Kind, Node, Record, Run, Runs, Stands, Value, Why, Wired,
};
use crate::structure;
use crate::visited::{Change, Names, Visited, is_particular};
use crate::way::Way;
use renderer_content::code::Compare;
use renderer_content::tree::{self, List, Node as Syntax, Tree};
use renderer_js::spot::{self, Sort};
use renderer_js::store::{Name, Store};
use renderer_page::source::Class;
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

impl Known {
    fn one((kind, text): (Kind, String), said: Rc<str>) -> Known {
        let run = Run {
            text: Some(text),
            from: Vec::new(),
        };
        let value = Value::Leaf {
            kind: Some(kind),
            runs: vec![run],
        };
        let node = Node {
            depth: 0,
            name: None,
            value,
        };
        Known {
            of: Rc::new(vec![node]),
            at: 0,
            said,
        }
    }
}

/// A hole that has no value of the run yet.
struct Open {
    record: u32,
    hole: Hole,
    sort: Option<Sort>,
    is_text: bool,
}

/// What a server is sent under a name, by any request.
enum Sent {
    /// This, by one to this path, and whether one to another had it too.
    One {
        path: String,
        value: (Kind, String),
        is_told: bool,
    },
    Several,
}

#[derive(Default)]
pub(crate) struct Examples {
    names: Names,
    pub bases: Bases,
    /// The first of each key: see [`keys`].
    known: HashMap<String, Known>,
    /// By the server and the name: see [`Examples::is_sent`].
    sent: HashMap<String, Sent>,
    open: HashMap<String, Vec<Open>>,
    /// The request that lists the identifiers behind an address, or those of a thing by its name, and the holes for such that wait for one.
    lists: HashMap<String, String>,
    unlisted: HashMap<String, Vec<(u32, Hole)>>,
    /// What the addresses of the run name many of, each as one, and the holes behind a word that may be such a thing.
    things: HashSet<String>,
    behind: HashMap<String, Vec<(u32, Hole, At)>>,
    /// The parts of records of which a better one was told, and those of which that was only what the page's own objects have.
    told: HashSet<(u32, u32)>,
    by_state: HashSet<(u32, u32)>,
    /// Those of which the request was told that lists its identifiers.
    listed: HashSet<(u32, u32)>,
    /// Those from arguments of which nothing is known but a name at most, by the code of the function: who calls it may come later, and says more.
    from_calls: HashMap<u32, Vec<FromCall>>,
    /// Those that got their name so.
    renamed: HashSet<(u32, u32)>,
}

/// Where a hole stands in the request of a record.
#[derive(Clone)]
struct Part {
    /// None for one that is not told: nobody hears what may stand better in it.
    record: Option<u32>,
    at: At,
    server: Rc<str>,
    path: Rc<str>,
    /// It is a part of a text, and not a whole value.
    is_text: bool,
    is_method: bool,
    /// The address begins with it.
    is_first: bool,
    /// The path had an empty text there, of nobody's.
    was_empty: bool,
}

struct FromCall {
    record: u32,
    part: Part,
    knows: Knows,
    hole: Hole,
}

/// A name without what tells `user_id`, `userId` and `user-id` apart.
fn key(name: &str) -> String {
    let all = name.chars().filter(|c| c.is_alphanumeric());
    all.flat_map(char::to_lowercase).collect()
}

/// The text of the runs, or `None` where a part of it is not known.
pub(crate) fn whole(runs: &Runs) -> Option<String> {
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
/// for that, where it was not shortened, what it takes by default, and what the most calls of the function have there.
pub(crate) struct Parameter {
    pub called: Option<String>,
    /// What the object of one is called that is an identifier.
    pub owner: Option<String>,
    pub default: Option<(Kind, String)>,
    pub given: Option<(Kind, String)>,
}

/// A place of the arguments of the function of this code, and what the call of that is called.
#[derive(Clone)]
pub(crate) struct Argument {
    pub code: u32,
    pub pointer: String,
    pub words: String,
}

/// `code`: that of the function.
pub(crate) fn parameter(store: &Store, callers: &Callers, code: u32, pointer: &str) -> Parameter {
    let (script, function) = store.source_of(code);
    let tree = &script.tree;
    let parts = pointer.split('/').skip(1);
    let parts: Vec<String> = parts
        .map(|part| part.replace("~1", "/").replace("~0", "~"))
        .collect();
    // What a function gives is called as what it was asked for, and else as the function is.
    let called = parts
        .iter()
        .rev()
        .find(|part| part.parse::<u32>().is_err() && *part != "()" && *part != spot::TEXT);
    let called = called.map(|part| {
        part.strip_prefix('(')
            .and_then(|part| part.strip_suffix(')'))
            .unwrap_or(part)
    });
    let mut called = called
        .filter(|name| !name.starts_with(ARGUMENT))
        .map(str::to_owned);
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
                at = named(store, tree, all, name);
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
    let default = default.and_then(|at| literal(store, tree, at));
    let place = place.and_then(|place| place.checked_sub(1));
    // What a function gives is in no call of another.
    let is_member = parts.iter().all(|part| !part.starts_with('('));
    let place = place.filter(|_| is_member);
    let whole = place.filter(|_| called.is_none() && parts.len() == 1);
    let says = whole.and_then(|place| callers.say(store, (code - function, code), place));
    let (says, owner) = says.unzip();
    let called = called.or(says);
    let given =
        place.and_then(|place| callers.give(store, (code - function, code), place, &parts[1..]));
    Parameter {
        called,
        owner: owner.flatten(),
        default,
        given,
    }
}

/// A value that the text of the page has at a place, but for an empty text.
pub(crate) fn literal(store: &Store, tree: &Tree, at: tree::At) -> Option<(Kind, String)> {
    let value = match tree.node(tree.bare(at)) {
        Syntax::Text(name) => (Kind::Text, store.text(name).to_string()),
        Syntax::Number(of) => (Kind::Number, renderer_js::number::text(of)),
        Syntax::Boolean(of) => (Kind::Truth, of.to_string()),
        Syntax::Array(List { count: 0, .. }) => (Kind::Json, "[]".to_owned()),
        Syntax::Object(List { count: 0, .. }) => (Kind::Json, "{}".to_owned()),
        _ => return None,
    };
    Some(value).filter(|(_, text)| !text.is_empty())
}

/// The value of the member of this name of an object, or of a pattern for one.
pub(crate) fn named(store: &Store, tree: &Tree, all: List, name: &str) -> Option<tree::At> {
    let value = |item: &tree::At| match tree.node(*item) {
        Syntax::Property { key, value, .. } => match tree.node(key) {
            Syntax::Text(key) if store.text(key).to_string() == *name => Some(value),
            _ => None,
        },
        _ => None,
    };
    tree.items(all).iter().find_map(value)
}

const ARGUMENT: &str = "argument ";

/// What a path knows of a value that it has not.
#[derive(Clone, Default)]
pub(crate) struct Knows {
    pub sort: Option<Sort>,
    /// What the page compares it with, or takes by default.
    pub asked: Option<(Kind, String, Why)>,
    pub called: Option<String>,
    /// See [`Parameter::owner`].
    pub owner: Option<String>,
    /// It was asked whether there is one, and the path has one.
    pub is_asked_for: bool,
    /// Where it is from, for one that the function was called with.
    pub argument: Option<Argument>,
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

/// What a path was asked of values in JSON, by their names, the last first.
pub(crate) type Values<'a> = HashMap<Name, Vec<&'a Wanted>>;

pub(crate) fn values_of(way: &Way) -> Values<'_> {
    let mut all = Values::new();
    for wanted in way.values.iter() {
        all.entry(wanted.held.name).or_default().push(&**wanted);
    }
    all
}

/// What the path was asked of the value of this name. `values`: [`values_of`] it.
pub(crate) fn knows(way: &Way, values: &Values<'_>, name: Name) -> Knows {
    let mut of = Knows::default();
    let is_wide = |sort| matches!(sort, None | Some(Sort::Object));
    let asked = |found: Option<(Kind, String)>| found.map(|(kind, text)| (kind, text, Why::Asked));
    for wanted in values.get(&name).into_iter().flatten() {
        of.is_asked_for |= match &wanted.what {
            Asks::Nullish | Asks::Is(Sort::Nothing) => !wanted.yes,
            Asks::Compare(compare, with)
                if with.as_ref().is_none_or(|of| of.to_string() == "null") =>
            {
                let is_equal = matches!(compare, Compare::Equal | Compare::StrictEqual);
                is_equal != wanted.yes
            }
            Asks::Truth => wanted.yes,
            _ => false,
        };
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
                    false => wanted.literal(false).flatten(),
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
    if !is_text {
        return filler_value(name, sort);
    }
    // What stands in a text is the text of the value.
    match filler_value(name, None) {
        (Kind::Json, _) => (Kind::Text, "text".to_owned()),
        (_, text) => (Kind::Text, text),
    }
}

/// The filler as a text, for what is typed in a field of this name.
pub(crate) fn filler_text(name: &str) -> String {
    filler_value(Some(name), Some(Sort::Text)).1
}

fn filler_value(name: Option<&str>, sort: Option<Sort>) -> (Kind, String) {
    let is = |kind, text: &str| (kind, text.to_owned());
    let mut words = name.map(words).unwrap_or_default();
    // What a value is compared with there is of its kind: `start_date_gte`.
    if words.len() > 1 {
        words.pop_if(|last| matches!(&last[..], "gt" | "gte" | "lt" | "lte" | "eq" | "ne"));
    }
    let last = words.last().map_or("", |word| &word[..]);
    let first = words.first().map_or("", |word| &word[..]);
    let text = match last {
        "id" => "1",
        "url" | "uri" | "href" | "src" | "link" | "origin" | "website" | "referrer" | "referer" => {
            "https://example.com/"
        }
        "email" | "mail" => "name@example.com",
        "date" | "time" | "at" | "timestamp" | "since" | "until" | "datetime" => {
            "2026-01-01T00:00:00Z"
        }
        _ => "text",
    };
    match sort {
        Some(Sort::Text) => return is(Kind::Text, text),
        Some(Sort::Number) => return is(Kind::Number, "1"),
        Some(Sort::Boolean) => return is(Kind::Truth, "true"),
        Some(Sort::List) => return is(Kind::Json, "[]"),
        Some(Sort::Object | Sort::Members) => return is(Kind::Json, "{}"),
        Some(Sort::Nothing) | None => {}
    }
    const NUMBERS: [&str; 16] = [
        "count", "limit", "offset", "page", "size", "total", "index", "number", "skip", "port",
        "width", "height", "amount", "price", "duration", "timeout",
    ];
    const TRUTHS: [&str; 12] = [
        "enabled", "disabled", "active", "archived", "pinned", "public", "deleted", "stream",
        "hidden", "required", "force", "visible",
    ];
    // What a client is told to do or to leave out, where another word says what: `dryRun`, `skipValidation`.
    let does = matches!(first, "is" | "has" | "can" | "enable" | "allow")
        || words.len() > 1 && matches!(first, "skip" | "dry" | "auto" | "should");
    const MANY: [&str; 4] = ["ss", "us", "is", "as"];
    if text != "text" {
        is(Kind::Text, text)
    } else if NUMBERS.contains(&last) {
        is(Kind::Number, "1")
    } else if TRUTHS.contains(&last) || does {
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
        Some(Body::Wire { fields, .. }) => {
            for field in fields {
                if let Wired::Leaf { runs, .. } | Wired::Bytes(runs) = &field.value {
                    let at = field.name.clone().map_or(At::Beside, At::Member);
                    all.extend(runs.iter().map(|_| at.clone()));
                }
            }
        }
        Some(Body::Bytes { .. }) | None => {}
    }
    all
}

/// What the document of a GraphQL request says of the variables beside it: of which sort each is, and whether it may be left out, by the run that stands
/// for it. GraphQL over HTTP §4.1 GraphQL-over-HTTP Request.
fn declared(record: &Record) -> HashMap<u32, (Option<Sort>, bool)> {
    let mut found = HashMap::new();
    let Some(Body::Json { nodes, .. }) = &record.body else {
        return found;
    };
    let before = record.method.len() + record.address.len();
    let of_headers = record.headers.iter().map(|(_, runs)| runs.len());
    let mut at = before + of_headers.sum::<usize>();
    // Of each request that a list of several has: its document, and its variables by their names.
    let mut document: Option<String> = None;
    let mut given: Vec<(String, u32)> = Vec::new();
    let mut variables_at = None;
    let mut ends = |document: &mut Option<String>, given: &mut Vec<(String, u32)>| {
        let given = std::mem::take(given);
        let Some(document) = document.take() else {
            return;
        };
        for of in graphql::variables(&document) {
            let run = given.iter().find(|(name, _)| name == of.name);
            found.extend(run.map(|(_, run)| (*run, (of.sort, of.is_optional))));
        }
    };
    for node in nodes {
        let name = node.name.as_ref().and_then(whole);
        at += node.name.as_ref().map_or(0, Vec::len);
        if variables_at.is_some_and(|depth| node.depth <= depth) {
            variables_at = None;
        }
        match (&node.value, name) {
            (Value::Object { .. }, Some(name)) if name == "variables" => {
                variables_at = Some(node.depth);
            }
            (Value::Object { .. }, None) => ends(&mut document, &mut given),
            (Value::Leaf { runs, .. }, Some(name)) if name == "query" => document = whole(runs),
            (Value::Leaf { runs, .. }, Some(name)) => {
                if let ([_], true) = (&runs[..], variables_at == Some(node.depth - 1)) {
                    given.push((name, at as u32));
                }
            }
            _ => {}
        }
        if let Value::Leaf { runs, .. } = &node.value {
            at += runs.len();
        }
    }
    ends(&mut document, &mut given);
    found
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
        // In a text a number is its digits.
        Some(Sort::Text) => *kind == Kind::Text || is_text && *kind == Kind::Number,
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
    let mut all = path
        .split('/')
        .filter(|of| !of.is_empty() && !of.contains("{}") && !is_of_all(of));
    let is_many = |of: &&str| of.len() > 3 && of.ends_with('s') && !of.ends_with("ss");
    let first = all.clone().next().unwrap_or_default();
    key(all.rfind(is_many).unwrap_or(first))
}

/// One of what a word names many of, if it does.
fn singular(word: &str) -> Option<String> {
    let ends = |all: &[&str]| all.iter().any(|end| word.ends_with(end));
    if word.len() < 4 || ends(&["ss", "us", "is"]) {
        return None;
    }
    if let Some(stem) = word.strip_suffix("ies") {
        return Some(format!("{stem}y"));
    }
    let by_two = ends(&["sses", "xes", "ches", "shes"]);
    word.strip_suffix(if by_two { "es" } else { "s" })
        .map(str::to_owned)
}

/// What a name is an identifier of, as `folder_id` is of a folder and `id` of something.
pub(crate) fn identifies(name: &str) -> Option<String> {
    let mut all = words(name);
    let last = all.pop()?;
    matches!(&last[..], "id" | "uuid" | "guid" | "slug").then(|| all.join("-"))
}

/// The thing of which the value there is an identifier that the server gives: by the name that the page's code has for it, or as a segment behind
/// one that names many of a thing.
fn thing(at: &At, called: Option<&str>, path: &str) -> Option<String> {
    let of_path = || {
        let noun = noun(path);
        Some(singular(&noun).unwrap_or(noun))
    };
    let named = |name: &str| {
        let of = identifies(name)?;
        if of.is_empty() { of_path() } else { Some(of) }
    };
    match at {
        At::Member(name) => named(name),
        At::Segment(before) => {
            let of = called.and_then(identifies);
            let mut last = before
                .rsplit('/')
                .filter(|of| !of.is_empty() && *of != "id");
            let many = || singular(last.next()?);
            of.filter(|of| !of.is_empty()).or_else(many)
        }
        At::File(_) | At::Beside | At::Name => None,
    }
}

/// The path before a segment, and nothing for what is none.
fn before(at: &At) -> &str {
    match at {
        At::Segment(before) => before.trim_end_matches('/'),
        _ => "",
    }
}

/// By what those of a thing are known, however its name is written.
fn of_thing(thing: &str) -> String {
    format!("the {}", key(thing))
}

/// Whether a segment is of the whole interface and says nothing of what is behind it: its name or its version.
fn is_of_all(segment: &str) -> bool {
    let version = segment.strip_prefix('v');
    segment == "api" || version.is_some_and(|of| of.parse::<u32>().is_ok())
}

/// The word that a segment stands behind, in the singular that it may have.
fn word_behind(at: &At) -> Option<String> {
    let At::Segment(before) = at else {
        return None;
    };
    let last = before.trim_end_matches('/').rsplit('/').next()?;
    words(last).pop().filter(|_| !last.contains('{'))
}

/// Whether the name is one of what a server gives to one that it knows, and no other server is to have: a token, a key, a password. A name that says the
/// same of something else is kept to its server too, which costs an example at most.
///
/// The words are a placeholder: they are those of the credentials in RFC 6749, RFC 6750, RFC 7617 and RFC 6265 and the usual names of a guard against a
/// request of another site.
fn is_secret(name: &str) -> bool {
    let is_one = |word: &String| {
        let all = [
            "token",
            "secret",
            "password",
            "passwd",
            "auth",
            "authorization",
            "credential",
            "credentials",
            "key",
            "apikey",
            "session",
            "sid",
            "csrf",
            "xsrf",
            "jwt",
            "bearer",
            "signature",
            "sig",
            "nonce",
            "cookie",
        ];
        all.contains(&&word[..]) || word.ends_with("token") || word.starts_with("sess")
    };
    words(name).iter().any(is_one)
}

/// Whether the value is a secret whatever its name is: RFC 7519 §3 JSON Web Token, and what stands behind a scheme of RFC 9110 §11.6.2 Authorization.
fn says_a_secret(value: &str) -> bool {
    ["eyJ", "Bearer ", "Basic "]
        .iter()
        .any(|of| value.starts_with(of))
}

/// Where a value is looked for: by its key at this address, then by its key where a request is about the same. A secret has one key, of its server.
fn keys(at: &At, called: Option<&str>, (server, path): (&str, &str)) -> Vec<String> {
    let of = |name: &str| {
        if is_secret(name) {
            let key = key(name);
            let is_known = !server.is_empty();
            return is_known
                .then(|| format!("secret {server} {key}"))
                .into_iter()
                .collect();
        }
        // A name of more than one word says what it is of, as `folder_id` does. One alone, as `name`, says it with what the request is about.
        let about = match words(name).len() {
            0 | 1 => noun(path),
            _ => String::new(),
        };
        let name = key(name);
        vec![format!("{path} {name}"), format!("{about} {name}")]
    };
    match at {
        At::Member(name) if key(name).is_empty() => Vec::new(),
        At::Member(name) => of(name),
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

fn is_file(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .is_some_and(|last| last.contains('.'))
}

/// Those of them that are of a place: what the visit has under a name alone counts only where it is one value, by `Names`.
fn keys_of_visit(at: &At, of: (&str, &str)) -> Vec<String> {
    let mut all = keys(at, None, of);
    all.retain(|key| !key.starts_with(' '));
    all
}

/// What such a key begins with, and that of a name that the person's visit has a value of.
const STATE: &str = "state ";
const VISIT: &str = "visit ";

/// Where a value is looked for that the visit or the page's own objects have under the name that the part has, or that the page's code has for it. None of a
/// secret goes to a server that it is not known to be of.
fn keys_of_state(at: &At, called: Option<&str>, server: &str) -> Vec<String> {
    let names = match at {
        At::Member(name) => [Some(&name[..]), called],
        At::Segment(_) => [None, called],
        _ => return Vec::new(),
    };
    let names = names.into_iter().flatten();
    let keys = names.filter_map(|name| Some((state(name)?, is_secret(name))));
    let keys: Vec<(String, bool)> = keys.collect();
    let own = keys
        .iter()
        .map(|(key, _)| visits_of(server, &key[STATE.len()..]));
    let open = keys.iter().filter(|(_, is_secret)| !is_secret);
    let visits = open.clone().map(|(key, _)| key.replacen(STATE, VISIT, 1));
    own.chain(visits)
        .chain(open.map(|(key, _)| key.clone()))
        .collect()
}

/// The key of a name that the visit has a value of where it spoke with this server.
fn visits_of(server: &str, key: &str) -> String {
    format!("{VISIT}{server} {key}")
}

/// The key of a name under which a value may stand for whatever has the name, and whether it is of one word: a number is one only of what the name says to
/// be a thing.
pub(crate) fn fits_a_name(name: &str, value: &(Kind, String)) -> Option<(String, bool)> {
    let is_one = match value.0 {
        Kind::Text => true,
        Kind::Number => identifies(name).is_some(),
        Kind::Truth | Kind::Null | Kind::Json => false,
    };
    let key = key(name);
    (is_one && key.len() > 2 && is_value(value)).then(|| (key, words(name).len() < 2))
}

/// Fewer letters are what a tool that shortens names leaves of one, or say nothing alone, as `id` does.
fn state(name: &str) -> Option<String> {
    let name = key(name);
    (name.len() > 2).then(|| format!("{STATE}{name}"))
}

/// Where a value is looked for that is the same wherever this server is sent one of the name.
fn key_of_server(server: &str, at: &At) -> Option<String> {
    match at {
        At::Member(name) if !server.is_empty() && !key(name).is_empty() => {
            Some(format!("{server} {}", key(name)))
        }
        _ => None,
    }
}

/// The origin that an address begins with, or nothing where a part of it is not known.
fn server_of(address: &Runs) -> String {
    let first = address.first().filter(|run| run.from.is_empty());
    let text = first
        .and_then(|run| run.text.as_deref())
        .unwrap_or_default();
    let host = text.split_once("://").map(|(scheme, rest)| {
        let end = rest.find('/')?;
        Some(&text[..scheme.len() + 3 + end])
    });
    host.flatten().unwrap_or_default().to_owned()
}

impl Examples {
    /// A request to this server has the value there. One that requests to two paths of it have, and none another of, is what the app sends it: the number
    /// of its account, its key, a language. It stands for what any other request has under the name.
    ///
    /// Residual. Not covered: a name that a third request has another value of, once the value was said for a hole. The next diff builds: a `Better`
    /// that takes it back. Absence shows as: a value said to be as in one request where the app sends several.
    fn is_sent(&mut self, server: &str, path: &str, at: &At, of: &Known, better: &mut Vec<Better>) {
        let Some(key) = key_of_server(server, at) else {
            return;
        };
        let value = json(&of.of, of.at).filter(is_value);
        let Some(value) = value.filter(|(kind, _)| *kind != Kind::Json) else {
            return;
        };
        let one = Sent::One {
            path: path.to_owned(),
            value: value.clone(),
            is_told: false,
        };
        match self.sent.entry(key.clone()).or_insert(one) {
            Sent::One {
                path: first,
                value: was,
                is_told,
            } if was.1 == value.1 => {
                if first != path && !std::mem::replace(is_told, true) {
                    self.learns(vec![key], of, better);
                }
            }
            sent @ Sent::One { .. } => {
                *sent = Sent::Several;
                self.known.remove(&key);
            }
            Sent::Several => {}
        }
    }

    /// Puts a value to its keys, and gives those that waited for one.
    fn learns(&mut self, all: Vec<String>, of: &Known, better: &mut Vec<Better>) {
        let Some(value) = json(&of.of, of.at).filter(is_value) else {
            return;
        };
        for key in all {
            let left = self.open.remove(&key).unwrap_or_default();
            let (now, left): (Vec<Open>, Vec<Open>) = left
                .into_iter()
                .partition(|open| fits(&value, open.sort, open.is_text));
            let is_state = key.starts_with(STATE);
            if !left.is_empty() {
                self.open.insert(key.clone(), left);
            }
            for open in now {
                let id = (open.record, open.hole.run);
                let is_new = !self.is_old(open.record, &open.hole);
                let is_new = is_new
                    && match is_state {
                        true => !self.told.contains(&id) && self.by_state.insert(id),
                        false => self.told.insert(id),
                    };
                if is_new {
                    better.push(Better {
                        record: open.record,
                        hole: open.hole.with(&value, of.said.clone()),
                    });
                }
            }
            self.known.entry(key).or_insert_with(|| of.clone());
        }
    }

    /// A server answered the page with this JSON.
    pub fn hears(&mut self, method: &str, address: &str, text: &str) -> Vec<Better> {
        self.is_answered((method, address), text, false)
    }

    /// `is_visits`: the visit was answered.
    fn is_answered(
        &mut self,
        (method, address): (&str, &str),
        text: &str,
        is_visits: bool,
    ) -> Vec<Better> {
        let own = |text: &str| {
            vec![Run {
                text: Some(text.to_owned()),
                from: Vec::new(),
            }]
        };
        let mut better = Vec::new();
        let body = structure::read("application/json".to_owned(), own(text), None);
        let (Body::Json { nodes, .. }, Some((path, _))) = (body, path_of(&own(address))) else {
            return better;
        };
        // A file says nothing of an API: Airflow's texts for its languages have "Dag ID" under `dagId`.
        if is_file(&path) {
            return better;
        }
        let server = server_of(&own(address));
        let who = if is_visits { "the visit's " } else { "" };
        let said: Rc<str> = format!("the reply to {who}{method} {path}").into();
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
            let member = At::Member(name.clone());
            let mut all = match is_visits {
                true => keys_of_visit(&member, (&server, &path)),
                false => keys(&member, None, (&server, &path)),
            };
            if key(&name) == "id" {
                all.push(below.clone());
            }
            self.learns(all, &known(at), &mut better);
        }
        better
    }

    /// The visit has these under their names, where it spoke with the server on that path. `said`: how a value of it is called.
    fn is_visits(
        &mut self,
        fields: Vec<(String, (Kind, String))>,
        ((server, path), said): ((&str, &str), &Rc<str>),
        better: &mut Vec<Better>,
    ) {
        let by = format!("{server}{path}");
        for (name, value) in fields {
            let Some((key, is_one_word)) = fits_a_name(&name, &value) else {
                continue;
            };
            if !is_particular(&value) && value.0 != Kind::Number {
                continue;
            }
            // A name of one word, as `aid`, says what it is of with where it stands.
            let mut keys = vec![(visits_of(server, &key), false)];
            if !is_secret(&name) && !says_a_secret(&value.1) {
                keys.push((format!("{VISIT}{key}"), is_one_word));
            }
            for (key, is_vague) in keys {
                match self.names.sees(key.clone(), is_vague, &value, &by) {
                    Change::Learns => {
                        let of = Known::one(value.clone(), said.clone());
                        self.learns(vec![key], &of, better);
                    }
                    Change::Forgets => drop(self.known.remove(&key)),
                    Change::Nothing => {}
                }
            }
        }
    }

    /// The visit asked for this, and had that reply.
    pub fn visits(&mut self, visited: &Visited) -> Vec<Better> {
        let record = visited.record();
        let mut better = Vec::new();
        let Some((path, query)) = path_of(&record.address) else {
            return better;
        };
        let server = server_of(&record.address);
        let method = &visited.method;
        let said: Rc<str> = format!("the visit's {method} {path}").into();
        let places = places(&record);
        let of = (&server[..], &path[..]);
        self.learns_of(&record, of, &query, &places, (&said, true), &mut better);
        for (at, _) in path.match_indices('/') {
            let (before, behind) = path.split_at(at + 1);
            let segment = behind.split('/').next().unwrap_or_default();
            let value = (Kind::Text, segment.to_owned());
            // The first of a path says nothing of what stands there on another server.
            if at > 0 && segment.contains(|c: char| c.is_ascii_digit()) {
                let of = Known::one(value, said.clone());
                self.learns(vec![format!("{before} /")], &of, &mut better);
            }
        }
        let [asked, heard] = visited.fields(&record);
        self.is_visits(asked, (of, &said), &mut better);
        if let Some(reply) = visited.reply.as_ref().filter(|_| !is_file(&path)) {
            better.extend(self.is_answered((method, &visited.address), reply, true));
            let said: Rc<str> = format!("the reply to the visit's {method} {path}").into();
            self.is_visits(heard, (of, &said), &mut better);
        }
        better
    }

    pub fn keeps(&mut self, place: &str, all: Vec<(String, (Kind, String))>) -> Vec<Better> {
        let mut better = Vec::new();
        self.is_visits(all, ((place, ""), &place.into()), &mut better);
        better
    }

    /// These are the names under which the page's own objects have one value: what is better now.
    pub fn sees(&mut self, all: Vec<(String, (Kind, String))>) -> Vec<Better> {
        let mut better = Vec::new();
        let said: Rc<str> = "the page's own state".into();
        self.known.retain(|key, _| !key.starts_with(STATE));
        let mut one: HashMap<String, Option<(Kind, String)>> = HashMap::new();
        let mut more: HashMap<String, Option<(Kind, String)>> = HashMap::new();
        let is_same = |of: &mut Option<(Kind, String)>, value: &(Kind, String)| {
            *of = of.take().filter(|of| of == value);
        };
        for (name, value) in all {
            // One that has its own name for a value is a list of names.
            let is_name = key(&value.1) == key(&name);
            let Some(key) = state(&name).filter(|_| !is_name) else {
                continue;
            };
            // `repoName` is what a function takes as `repo`, and `ownerLogin` as `owner`: seen on a site that shows a repository.
            let mut thing = words(&name);
            let is_of = |last: &mut String| matches!(&last[..], "name" | "login" | "slug");
            if thing.pop_if(is_of).is_some()
                && let Some(key) = state(&thing.concat())
            {
                let of = more.entry(key).or_insert_with(|| Some(value.clone()));
                is_same(of, &value);
            }
            let of = one.entry(key).or_insert_with(|| Some(value.clone()));
            is_same(of, &value);
        }
        for (key, value) in more {
            one.entry(key).or_insert(value);
        }
        for (key, value) in one {
            if let Some(value) = value {
                self.learns(vec![key], &Known::one(value, said.clone()), &mut better);
            }
        }
        better
    }

    /// Says of each part of the request that no path had what may stand there, and learns the values that it has: what is better now for parts of
    /// records that were said before. `knows`: what the path knows of a run. `learns`: whether it does the second.
    pub fn says(
        &mut self,
        record: &mut Record,
        knows: impl Fn(&Run) -> Knows,
        learns: bool,
    ) -> Vec<Better> {
        let opened = match record.uncalled {
            Some(_) => opened::opens(record),
            None => HashMap::new(),
        };
        let elsewhere = self.begins_elsewhere(record, &knows);
        let opened: HashMap<u32, Was> = match elsewhere {
            // The page's own address is gone from before this one.
            Some(_) => opened.into_iter().map(|(at, was)| (at - 1, was)).collect(),
            None => opened,
        };
        let places = places(record);
        let runs = record.runs();
        debug_assert!(
            places.len() == runs.len(),
            "each part has a place in the request"
        );
        let (path, query) = path_of(&record.address).unwrap_or_default();
        let (path, server): (Rc<str>, Rc<str>) = (path.into(), server_of(&record.address).into());
        let is_bare = record.are_bare();
        let declared = declared(record);
        let mut holes = Vec::new();
        let in_address = record.method.len() + record.address.len();
        for (i, (run, at)) in runs.iter().zip(&places).enumerate() {
            if run.text.is_some() {
                continue;
            }
            let mut of = knows(run);
            let is_text = !is_bare[i];
            let was_empty = opened.get(&(i as u32)) == Some(&Was::Empty);
            if was_empty {
                of.sort = Some(Sort::Text);
            }
            let declared = declared.get(&(i as u32));
            if let Some((Some(sort), _)) = declared {
                of.sort = Some(*sort);
            }
            let is_query =
                matches!(at, At::Member(_)) && (record.method.len()..in_address).contains(&i);
            let hole = Hole {
                run: i as u32,
                kind: Kind::Text,
                called: of.called.clone(),
                is_optional: is_query && of.is_asked_for || declared.is_some_and(|of| of.1),
                stands: Stands {
                    text: String::new(),
                    why: Why::Made,
                },
            };
            let begins = elsewhere.as_ref();
            if let Some(stands) = begins.filter(|_| i == record.method.len()) {
                let stands = stands.clone();
                holes.push(Hole { stands, ..hole });
                continue;
            }
            let part = Part {
                record: learns.then_some(record.number),
                at: at.clone(),
                server: server.clone(),
                path: path.clone(),
                is_text,
                is_method: i < record.method.len(),
                is_first: is_text && *at == At::Beside && i == record.method.len(),
                was_empty,
            };
            holes.push(self.stands(&part, of, hole));
        }
        record.holes = holes;
        let method = whole(&record.method).unwrap_or_default();
        let said: Rc<str> = format!("{method} {path}").into();
        let mut better = Vec::new();
        if !learns {
            return better;
        }
        self.learns_of(
            record,
            (&server, &path),
            &query,
            &places,
            (&said, false),
            &mut better,
        );
        self.has_things(&path, &mut better);
        self.lists(&method, &path, &said, &mut better);
        better
    }

    /// What may stand in the hole.
    fn stands(&mut self, part: &Part, of: Knows, mut hole: Hole) -> Hole {
        let (at, is_text) = (&part.at, part.is_text);
        let mut keys = keys(at, of.called.as_deref(), (&part.server, &part.path));
        keys.extend(key_of_server(&part.server, at));
        let states = keys_of_state(at, of.called.as_deref(), &part.server);
        let known = keys.iter().filter_map(|key| self.known.get(key));
        let known = known.filter_map(|of| Some((json(&of.of, of.at)?, of.said.clone())));
        let known = { known }.find(|(value, _)| fits(value, of.sort, is_text));
        if let Some((value, said)) = known {
            return hole.with(&value, said);
        }
        let of_state = states.iter().filter_map(|key| self.known.get(key));
        let of_state = of_state.filter_map(|of| Some((json(&of.of, of.at)?, of.said.clone())));
        let of_state = { of_state }.find(|(value, _)| fits(value, of.sort, is_text));
        let is_named = matches!(of.sort, None | Some(Sort::Text | Sort::Number));
        let thing = thing(at, of.called.as_deref(), &part.path);
        let word = word_behind(at);
        let is_number = of.sort == Some(Sort::Number);
        if is_number && !is_text {
            hole.kind = Kind::Number;
        }
        let asked = of.asked.clone();
        let asked = asked.filter(|(kind, text, _)| fits(&(*kind, text.clone()), of.sort, is_text));
        // What has a `/` is no segment of a path.
        let is_segment = matches!(at, At::Segment(_));
        let asked = asked.filter(|(_, text, _)| !is_segment || !text.contains('/'));
        if let Some((kind, text, why)) = asked {
            hole.kind = if is_text { Kind::Text } else { kind };
            hole.stands = Stands { text, why };
        } else if let Some((value, said)) = of_state {
            return hole.with(&value, said);
        } else if part.was_empty {
            // It stays what the path has, and nobody's.
        } else if is_named
            && let Some(thing) = thing.or_else(|| {
                let is_one =
                    |of: &String| self.things.contains(of) || self.lists.contains_key(before(at));
                word.clone().filter(is_one)
            })
        {
            self.is_of_server(part.record, &mut hole, &thing, at, is_number);
        } else if is_named && let Some(owner) = &of.owner {
            let thing = words(owner).join("-");
            self.is_of_server(part.record, &mut hole, &thing, at, is_number);
            // What the path says is nearer, if it comes to say something.
            if let Some(word) = word {
                let of = self.behind.entry(word).or_default();
                of.extend(part.record.map(|of| (of, hole.clone(), at.clone())));
            }
        } else {
            let name = match at {
                At::Member(name) => Some(&name[..]),
                At::Segment(_) => Some(of.called.as_deref().unwrap_or("id")),
                _ => of.called.as_deref(),
            };
            let (kind, text) = match at {
                At::Beside if part.is_method => (Kind::Text, "POST".to_owned()),
                At::Beside if part.is_first => (Kind::Text, "https://example.com".to_owned()),
                At::Beside if name.is_none() && !is_text => {
                    filler(None, of.sort.or(Some(Sort::Members)), false)
                }
                At::Name => (Kind::Text, "name".to_owned()),
                _ => filler(name, of.sort, is_text),
            };
            (hole.kind, hole.stands.text) = (kind, text);
            if let Some(word) = word.filter(|_| is_named) {
                let of = self.behind.entry(word).or_default();
                of.extend(part.record.map(|of| (of, hole.clone(), at.clone())));
            }
        }
        // What the page's code has there is nearer than what another object of it has.
        let is_open = matches!(hole.stands.why, Why::Made | Why::Server(_));
        let Some(record) = part.record else {
            return hole;
        };
        for key in keys
            .into_iter()
            .chain(states.into_iter().filter(|_| is_open))
        {
            self.open.entry(key).or_default().push(Open {
                record,
                hole: hole.clone(),
                sort: of.sort,
                is_text,
            });
        }
        if is_open && let Some(argument) = &of.argument {
            let all = self.from_calls.entry(argument.code).or_default();
            all.push(FromCall {
                record,
                part: part.clone(),
                hole: hole.clone(),
                knows: of,
            });
        }
        hole
    }

    /// A script came that calls these: what is better now for the parts of records that came from arguments of such a function.
    pub fn hears_calls(&mut self, store: &Store, callers: &Callers, calls: &Calls) -> Vec<Better> {
        let is_its = |code: &u32| {
            let (_, function) = store.source_of(*code);
            callers.has_call(calls, code - function, *code)
        };
        let mut codes: Vec<u32> = self.from_calls.keys().copied().filter(is_its).collect();
        codes.sort_unstable();
        let mut better = Vec::new();
        for code in codes {
            for mut of in self.from_calls.remove(&code).unwrap_or_default() {
                let id = (of.record, of.hole.run);
                let argument = of.knows.argument.as_ref().expect("it is from one");
                let says = parameter(store, callers, code, &argument.pointer);
                let given = says.given.map(|(kind, text)| {
                    let why = format!("a call of {}", argument.words);
                    (kind, text, Why::Page(why))
                });
                let is_news = of.knows.called.is_none() && says.called.is_some()
                    || of.knows.asked.is_none() && given.is_some();
                if !is_news || self.told.contains(&id) {
                    self.from_calls.entry(code).or_default().push(of);
                    continue;
                }
                of.knows.called = of.knows.called.or(says.called);
                of.knows.owner = of.knows.owner.or(says.owner);
                of.knows.asked = of.knows.asked.or(given);
                of.hole.called.clone_from(&of.knows.called);
                self.renamed.insert(id);
                let hole = self.stands(&of.part, of.knows, of.hole);
                if !matches!(hole.stands.why, Why::Made | Why::Server(_)) {
                    self.told.insert(id);
                }
                better.push(Better {
                    record: of.record,
                    hole,
                });
            }
        }
        better
    }

    /// Whether the hole has a name by now that this one of before has not.
    fn is_old(&self, record: u32, hole: &Hole) -> bool {
        hole.called.is_none() && self.renamed.contains(&(record, hole.run))
    }

    /// Where an address begins with what no path had, and the run knows an address for that, or the page's code calls it one: the base of the page stands before it only since it is
    /// not known. That goes from the record, and this stands in the place of what is not known.
    ///
    /// Residual. Not covered: an address that the run knows only behind the record. The next diff builds: a `Better` that says the origin too. Absence
    /// shows as: a request to the page's own origin whose first part of the path is an address.
    fn begins_elsewhere(
        &self,
        record: &mut Record,
        knows: &impl Fn(&Run) -> Knows,
    ) -> Option<Stands> {
        let [first, second, ..] = &record.address[..] else {
            return None;
        };
        let origin = first.text.as_deref().filter(|_| first.from.is_empty())?;
        if !self.bases.has(origin) || second.text.is_some() {
            return None;
        }
        let of = knows(second);
        let at = At::Segment("/".to_owned());
        let called = of.called.as_deref();
        let states = keys_of_state(&at, called, "");
        let known = keys(&at, called, ("", "/")).into_iter().chain(states);
        let known = known.filter_map(|key| {
            let of = self.known.get(&key)?;
            let (_, text) = json(&of.of, of.at)?;
            Some((text, Why::Elsewhere(of.said.to_string())))
        });
        let asked = of.asked.clone().map(|(_, text, why)| (text, why));
        // The page's code calls it one, and the run has none.
        let made = called.map(|name| (filler_value(Some(name), Some(Sort::Text)).1, Why::Made));
        let mut all = known.chain(asked).chain(made);
        let (text, why) = all.find(|(text, _)| filled::is_address(text))?;
        record.address.remove(0);
        Some(Stands { text, why })
    }

    /// The hole is an identifier of such a thing.
    fn is_of_server(
        &mut self,
        record: Option<u32>,
        hole: &mut Hole,
        thing: &str,
        at: &At,
        is_number: bool,
    ) {
        let keys = [before(at).to_owned(), of_thing(thing)];
        let list = keys.iter().find_map(|key| self.lists.get(key).cloned());
        hole.stands.text = match is_number {
            true => "1".to_owned(),
            false => format!("{thing}-id"),
        };
        let is_known = list.is_some();
        hole.stands.why = Why::Server(list);
        for key in keys.into_iter().filter(|key| !is_known && !key.is_empty()) {
            let of = self.unlisted.entry(key).or_default();
            of.extend(record.map(|record| (record, hole.clone())));
        }
    }

    /// What the path names many of are things from here on, of which a value behind the word is an identifier.
    fn has_things(&mut self, path: &str, better: &mut Vec<Better>) {
        for segment in path.split('/').filter(|of| !of.contains(['{', '.'])) {
            let word = words(segment).pop();
            let Some(thing) = word.and_then(|word| singular(&word)) else {
                continue;
            };
            if !self.things.insert(thing.clone()) {
                continue;
            }
            for (record, mut hole, at) in self.behind.remove(&thing).unwrap_or_default() {
                if !self.told.contains(&(record, hole.run)) && !self.is_old(record, &hole) {
                    self.is_of_server(Some(record), &mut hole, &thing, &at, false);
                    better.push(Better { record, hole });
                }
            }
        }
    }

    /// A request for this path gives what stands behind it, and those of a thing where it ends at what names many of one. One for `<path>/search` does the
    /// same for the path: of 42 such requests of the apps of `testing/apps.mjs` 41 list what the word before says, by their names.
    fn lists(&mut self, method: &str, path: &str, said: &str, better: &mut Vec<Better>) {
        let path = path.trim_end_matches('/');
        let last = |path: &str| path.rsplit('/').next().unwrap_or_default().to_owned();
        let path = match (method, &last(path)[..]) {
            ("GET", "all") | ("GET" | "POST", "list" | "search") => {
                path.rsplit_once('/').map_or(path, |(before, _)| before)
            }
            ("GET", _) => path,
            _ => return,
        };
        let last = last(path);
        if last.is_empty() || last.contains(['{', '.']) || is_of_all(&last) {
            return;
        }
        let word = words(&last).pop();
        let waits = word.and_then(|word| self.behind.get(&word));
        let waits = waits.into_iter().flatten();
        let waits = waits.filter(|(_, _, at)| before(at) == path);
        for (record, mut hole, at) in waits.cloned().collect::<Vec<_>>() {
            if let Some(word) = word_behind(&at)
                && !self.told.contains(&(record, hole.run))
                && !self.is_old(record, &hole)
                && self.listed.insert((record, hole.run))
            {
                hole.stands.text = format!("{word}-id");
                hole.stands.why = Why::Server(Some(said.to_owned()));
                better.push(Better { record, hole });
            }
        }
        let thing = singular(&last).map(|thing| of_thing(&thing));
        for key in [path.to_owned()].into_iter().chain(thing) {
            // One that needs an identifier itself is further, and then a look for some of them.
            let far = |said: &str| {
                let is_look = said.ends_with("/search") || said.ends_with("/all");
                (said.matches('{').count(), is_look)
            };
            let is_nearer = |was: &String| far(was) <= far(said);
            if self.lists.get(&key).is_some_and(is_nearer) {
                continue;
            }
            for (record, mut hole) in self.unlisted.remove(&key).unwrap_or_default() {
                let is_told = self.told.contains(&(record, hole.run)) || self.is_old(record, &hole);
                if !is_told && self.listed.insert((record, hole.run)) {
                    hole.stands.why = Why::Server(Some(said.to_owned()));
                    better.push(Better { record, hole });
                }
            }
            self.lists.insert(key, said.to_owned());
        }
    }

    fn learns_of(
        &mut self,
        record: &Record,
        (server, path): (&str, &str),
        query: &Runs,
        places: &[At],
        (said, is_visits): (&Rc<str>, bool),
        better: &mut Vec<Better>,
    ) {
        let keys_of = |at: &At| match is_visits {
            true => keys_of_visit(at, (server, path)),
            false => keys(at, None, (server, path)),
        };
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
        // What a person types is an example already, of nobody's.
        let is_entered = |run: &Run| {
            let mut from = run.from.iter();
            from.any(|of| record.sources[of.source as usize].class == Class::Person)
        };
        let behind = record.method.len();
        // What a source has in a segment may be several runs, one for each unit that is spelled another way there.
        let runs: Vec<_> = record.address.iter().zip(&places[behind..]).collect();
        let is_one = |(a, at): &(&Run, &At), (b, next): &(&Run, &At)| {
            at == next && a.from.is_empty() == b.from.is_empty()
        };
        for of in runs.chunk_by(is_one) {
            let at = of[0].1;
            let is_value = |(run, _): &(&Run, &At)| {
                let is_part = run.text.as_ref().is_some_and(|text| !text.contains('/'));
                !run.from.is_empty() && !is_entered(run) && is_part
            };
            if matches!(at, At::Segment(_)) && of.iter().all(is_value) {
                let runs: Runs = of.iter().map(|(run, _)| (*run).clone()).collect();
                self.learns(keys_of(at), &one(&runs), better);
            }
        }
        let mut entries = structure::fields_of(query);
        if let Some(Body::Form { entries: all, .. }) = &record.body {
            entries.extend(all.iter().filter(|of| of.file.is_none()).cloned());
        }
        let entries = entries.into_iter();
        let entries = entries.filter_map(|of| Some((whole(&of.name)?, of.value)));
        for (name, value) in entries.chain(record.headers.iter().cloned()) {
            if value.iter().any(is_entered) {
                continue;
            }
            let (at, value) = (At::Member(name), one(&value));
            self.is_sent(server, path, &at, &value, better);
            self.learns(keys_of(&at), &value, better);
        }
        if let Some(Body::Json { nodes, .. }) = &record.body {
            let nodes = Rc::new(nodes.clone());
            for (at, node) in nodes.iter().enumerate() {
                let inside = nodes[at + 1..].iter();
                let inside = inside.take_while(|of| of.depth > node.depth);
                let has_entered = [node].into_iter().chain(inside).any(|of| match &of.value {
                    Value::Leaf { runs, .. } => runs.iter().any(is_entered),
                    Value::Object { .. } | Value::List(_) => false,
                });
                if has_entered {
                    continue;
                }
                if let Some(name) = node.name.as_ref().and_then(whole) {
                    let of = Known {
                        of: nodes.clone(),
                        at,
                        said: said.clone(),
                    };
                    let name = At::Member(name);
                    self.is_sent(server, path, &name, &of, better);
                    self.learns(keys_of(&name), &of, better);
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
