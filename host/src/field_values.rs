//! Which values a field of an endpoint has over all requests of it, and how each is known: docs/spec/tool-output.md, "The values of a field". A field
//! is one by its way in the query or the body, whatever format that is in. Whether they are all that there are is said where the page's own code
//! or its control says so, and never by how many were seen.

pub mod apart;

use std::cell::Cell;
use std::collections::{HashMap, HashSet};

use apiclient_view::asked::{Trail, What, Words};
use apiclient_view::body::{Composed, LeafKind, Node, NodeValue, Wire};
use apiclient_view::endpoint::{ObservedRequest, ObservedRow, Part};
use apiclient_view::surface::{ApiRow, Body, BodyContent, Domain, Location, Param};
use apiclient_view::unknown::{How, Read, Span, Stands, Why};

use crate::plain_words;
use crate::request_text::{RequestText, is_made, part_name};
use crate::wire_body;
use apiclient_zone::json_fields::is_unset;
use url::Url;

/// A step on the way to a field.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Step {
    /// A member of an object, or a field of a form or of a query.
    Name(String),
    /// A field of a Protocol Buffers message.
    Number(u32),
    /// Any item of a list.
    Item,
}

/// Where a field stands in a request, the same in each.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Way {
    /// `path`, `query` or `body`.
    pub part: &'static str,
    pub steps: Vec<Step>,
}

/// How a value is known, the best first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Known {
    /// The page itself sent the request with it.
    Sent,
    /// A path of the page's code computed the request with it, and with no other there.
    Computed,
    /// It is an option of the control that the value comes from.
    Offered,
    /// The page's code compares the source with it, and no request with it was reached.
    Compared,
    /// A path went on with it where others may stand.
    Example,
}

/// Where a value stands in one request.
#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    pub way: Way,
    /// What a reader calls it, as `send_form::Field::name` has it.
    pub name: String,
    /// Its param or its node, by the number that it has there.
    pub at: usize,
    /// Which of those with the same step it is, for each step.
    nth: Vec<u32>,
}

/// A value of one request.
#[derive(Clone, PartialEq, Debug)]
pub struct Leaf {
    pub place: Place,
    /// None where nothing is known to stand there.
    text: Option<String>,
    known: Known,
    /// The path had no text there, and this one stands for it.
    is_stand: bool,
    /// Nobody has that.
    is_made: bool,
    /// The request had it once, and has another by now.
    is_earlier: bool,
    /// It is a number that no source has a part in: a count is any constant of the page's by chance.
    is_count: bool,
    /// The path put it together of its own, as a time, a random number or a signature: another has another.
    is_drawn: bool,
    offers: Option<(Vec<String>, bool)>,
    /// What it was read from, where it is that as it stood there.
    read: Option<(String, Vec<String>)>,
}

/// The values of one record, or of one request that the page sent.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Leaves {
    pub all: Vec<Leaf>,
    /// The segments of its path, and how they are known.
    path: Vec<String>,
    path_is: Option<Known>,
    is_sent: bool,
    /// What the paths to it compared each source with, by its name and the way in it.
    compared: Vec<((String, Vec<String>), String)>,
    /// The page whose solver made it.
    page: Option<u64>,
    is_cut: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Value {
    pub text: String,
    pub known: Known,
    /// The first of the endpoint's requests that has it now, by its place among them.
    pub member: Option<usize>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FieldValues {
    pub way: Way,
    pub name: String,
    pub values: Vec<Value>,
    whole: Whole,
    /// Whether a request has several of it at once, as the items of a list are.
    pub is_list: bool,
}

/// What it takes for the values to be all that there are.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Whole {
    Is,
    /// Once the solvers of these pages are done: no path that they made came here with another.
    Once(HashSet<u64>),
    Not,
}

impl FieldValues {
    /// `done`: the pages whose solvers have run what they can reach.
    fn is_all(&self, done: &HashSet<u64>) -> bool {
        match &self.whole {
            Whole::Is => true,
            Whole::Once(pages) => pages.is_subset(done),
            Whole::Not => false,
        }
    }

    /// Once the values are all, what the page's code compares the field's source with and asks for no such request is none of them.
    pub fn settles(&mut self, done: &HashSet<u64>) {
        if matches!(self.whole, Whole::Once(_)) && self.is_all(done) {
            self.values.retain(|of| of.known != Known::Compared);
        }
    }

    /// What is said before the values.
    pub fn how(&self, done: &HashSet<u64>) -> &'static str {
        match (self.is_all(done), self.is_list) {
            (true, false) => "one of",
            (true, true) => "some of",
            (false, _) => "for example",
        }
    }
}

/// Where a value stands in a request, and its text.
pub type Said<'l> = (&'l Way, &'l [u32], Option<&'l str>);

/// A request of an endpoint, by its place among those.
pub type Request<'l> = (usize, &'l Leaves);

/// How many of the last questions of a path are looked through. A placeholder that no measurement stands behind; what was asked before them may
/// leave a value an example that is the only one.
const QUESTIONS: usize = 4096;

/// How many options, and texts that a source is compared with, are kept of one.
const KEPT: usize = 256;

type Source = (String, Vec<String>);

/// The whole text, where it is known.
fn whole(of: &Words) -> Option<String> {
    let units = |text: &str| text.encode_utf16().count();
    if units(&of.begin) == of.length as usize {
        return Some(of.begin.clone());
    }
    let behind = of.behind.as_ref()?;
    (units(behind) == of.length as usize).then(|| behind.to_string())
}

/// The one text that the question is about.
fn asked(of: &What) -> Option<String> {
    match of {
        What::Equals(text) => whole(text),
        What::Number([(least, true), (most, true)]) if least == most => Some(least.to_string()),
        _ => None,
    }
}

/// The sources that the path holds to one text each, and what it compared with any.
fn questions(trail: &Trail) -> (HashSet<Source>, Vec<(Source, String)>) {
    let (mut held, mut compared) = (HashSet::new(), Vec::new());
    for of in trail.questions().take(QUESTIONS) {
        let ([from], Some(text)) = (&of.of[..], asked(&of.what)) else {
            continue;
        };
        if from.how == How::Made {
            continue;
        }
        let source = (from.source.clone(), from.path.clone());
        if of.yes {
            held.insert(source.clone());
        }
        if compared.len() < KEPT {
            compared.push((source, text));
        }
    }
    // The first that was asked stands first.
    compared.reverse();
    (held, compared)
}

/// Whether the path holds what was read there to one text: that, or what it is a part of.
fn is_held(held: &HashSet<Source>, read: &Read) -> bool {
    let mut at = (read.source.clone(), read.path.clone());
    loop {
        if held.contains(&at) {
            return true;
        }
        if at.1.pop().is_none() {
            return false;
        }
    }
}

/// What ECMAScript's ToString makes of a value that was not there, or that is no text.
const NO_VALUES: [&str; 2] = ["undefined", "[object Object]"];

struct Made<'a> {
    held: &'a HashSet<Source>,
    /// The texts that the page's code names, or none where all are the page's own word.
    written: Option<HashSet<&'a str>>,
    /// How a value of the page's own is known.
    own: Known,
}

impl Made<'_> {
    fn leaf(&self, place: Place, kind: LeafKind, spans: &[Span], of: &Domain) -> Leaf {
        let unknowns = || spans.iter().filter_map(|of| of.unknown.as_ref());
        let is_one = |read: &Read| is_held(self.held, read);
        let text: Option<String> = spans.iter().map(Span::value).collect();
        let is_word = matches!(kind, LeafKind::Boolean | LeafKind::Null);
        let is_written = |text: &String| match &self.written {
            Some(written) => is_word || text.is_empty() || written.contains(&text[..]),
            None => true,
        };
        let is_drawn = unknowns().next().is_none() && !text.as_ref().is_some_and(is_written);
        let is_number = |text: &String| text.parse::<f64>().is_ok();
        let is_count = unknowns().next().is_none() && text.as_ref().is_some_and(is_number);
        let is_known =
            !is_drawn && unknowns().all(|of| !of.reads.is_empty() && of.reads.iter().all(is_one));
        // What stands there is the page's word all the same.
        let is_named = matches!(
            spans,
            [Span {
                stands: Some(Stands {
                    why: Why::Asked | Why::Page(_),
                    ..
                }),
                ..
            }]
        );
        let mut reads = unknowns().flat_map(|of| &of.reads);
        let read = match (reads.next(), reads.next(), spans) {
            (Some(read), None, [_]) if read.how != How::Made => Some(read),
            _ => None,
        };
        let options = of.options.iter().take(KEPT).map(|(value, _)| value.clone());
        Leaf {
            place,
            text,
            known: match is_known {
                true => self.own,
                false if is_named => Known::Compared,
                false => Known::Example,
            },
            is_earlier: false,
            is_count,
            is_drawn,
            is_stand: spans.iter().any(|of| of.text.is_none()),
            is_made: { spans.iter() }.any(|of| of.stands.as_ref().is_some_and(is_made)),
            offers: (!of.options.is_empty()).then(|| (options.collect(), of.is_free)),
            read: read.map(|of| (of.source.clone(), of.path.clone())),
        }
    }

    fn earlier(&self, place: Place, text: &str) -> Leaf {
        Leaf {
            text: Some(text.to_owned()),
            is_earlier: true,
            ..own_leaf(place, self.own)
        }
    }

    fn body(&self, of: &Composed, all: &mut Vec<Leaf>) {
        /// A container around the node, and how many of each step there were in it.
        struct Around {
            depth: usize,
            counts: HashMap<Step, u32>,
        }
        let mut around: Vec<Around> = Vec::new();
        // None for a node that is what its holder is.
        let mut whole: Vec<Option<(Step, u32, String)>> = Vec::new();
        for (at, node) in of.nodes.iter().enumerate() {
            while around.last().is_some_and(|of| of.depth >= node.depth) {
                around.pop();
            }
            // The body itself has no step.
            whole.truncate(around.len().saturating_sub(1));
            if let Some(holder) = around.last_mut() {
                whole.push(step(node).map(|step| {
                    let count = holder.counts.entry(step.clone()).or_default();
                    let nth = std::mem::replace(count, *count + 1);
                    (step, nth, wire_body::label(node).unwrap_or_default())
                }));
            }
            let place = || {
                let all = || whole.iter().flatten();
                let name = wire_body::joined(all().map(|(.., name)| &name[..]));
                Place {
                    way: Way {
                        part: "body",
                        steps: all().map(|(step, ..)| step.clone()).collect(),
                    },
                    name: match name.is_empty() {
                        true => "body".to_owned(),
                        false => name,
                    },
                    at,
                    nth: all().map(|(_, nth, _)| *nth).collect(),
                }
            };
            match &node.value {
                NodeValue::Leaf(leaf) if leaf.kind == LeafKind::File => {}
                _ if is_unset(node) => {}
                NodeValue::Leaf(leaf) => {
                    all.push(self.leaf(place(), leaf.kind, &leaf.spans, &leaf.domain));
                    all.extend(leaf.others.iter().map(|text| self.earlier(place(), text)));
                }
                NodeValue::Bytes(spans) => {
                    let is_own = spans.iter().all(|of| of.unknown.is_none());
                    let text = node.may_be_text.clone();
                    let known = if is_own { self.own } else { Known::Example };
                    all.extend(text.map(|text| Leaf {
                        text: Some(text),
                        ..own_leaf(place(), known)
                    }));
                }
                _ => around.push(Around {
                    depth: node.depth,
                    counts: HashMap::new(),
                }),
            }
        }
    }

    fn of(&self, params: &[Param], body: Option<&Body>) -> Vec<Leaf> {
        let mut all = Vec::new();
        let mut counts: HashMap<String, u32> = HashMap::new();
        for (at, param) in params.iter().enumerate() {
            if param.location != Location::Query {
                continue;
            }
            let name = plain_words::decoded(&param.name);
            let count = counts.entry(name.clone()).or_default();
            let place = Place {
                way: Way {
                    part: "query",
                    steps: vec![Step::Name(name.clone())],
                },
                name,
                at,
                nth: vec![*count],
            };
            *count += 1;
            let mut texts = param
                .examples
                .iter()
                .map(|of| plain_words::decoded(&of.text));
            let span = Span {
                text: texts.next().filter(|_| param.stands.is_none()),
                unknown: param.unknown.clone(),
                stands: param.stands.clone(),
                ..Span::default()
            };
            let kind = LeafKind::String;
            all.push(self.leaf(place.clone(), kind, &[span], &param.domain));
            all.extend(texts.map(|text| self.earlier(place.clone(), &text)));
        }
        if let Some(BodyContent::Composed(of)) = body.map(|of| &of.content) {
            self.body(of, &mut all);
        }
        all
    }
}

/// One without a text.
fn own_leaf(place: Place, known: Known) -> Leaf {
    Leaf {
        place,
        text: None,
        known,
        is_stand: false,
        is_made: false,
        is_earlier: false,
        is_count: false,
        is_drawn: false,
        offers: None,
        read: None,
    }
}

/// The same as `apiclient_zone::json_fields::step`.
fn step(node: &Node) -> Option<Step> {
    Some(match (node.wire, &node.name) {
        (Some(Wire::Within), _) => return None,
        (Some(Wire::Field { number, .. } | Wire::Place { number }), _) => Step::Number(number),
        (_, Some(name)) => Step::Name(name.text.clone()),
        _ => Step::Item,
    })
}

impl Leaves {
    pub fn recorded(row: &ApiRow) -> Leaves {
        let (held, compared) = questions(&row.asked);
        let made = Made {
            held: &held,
            written: Some(row.written.iter().map(String::as_str).collect()),
            own: Known::Computed,
        };
        let is_held = |of: &Span| {
            let mut reads = of.unknown.iter().flat_map(|of| &of.reads).peekable();
            of.unknown.is_none() || reads.peek().is_some() && reads.all(|of| is_held(&held, of))
        };
        let path_is = match row.address.iter().all(is_held) {
            true => Known::Computed,
            false => Known::Example,
        };
        let is_whole = row.address.iter().all(|of| of.text.is_some());
        Leaves {
            all: made.of(&row.params, row.body.as_ref()),
            path: segments(&RequestText::new(row).address),
            path_is: is_whole.then_some(path_is),
            is_sent: false,
            compared,
            page: row.made.map(|of| of.page),
            is_cut: row.is_cut,
        }
    }

    /// Those of each request of the row.
    pub fn sent(row: &ObservedRow) -> Vec<Leaves> {
        row.requests.iter().map(Leaves::of).collect()
    }

    pub fn of(request: &ObservedRequest) -> Leaves {
        let made = Made {
            held: &HashSet::new(),
            written: None,
            own: Known::Sent,
        };
        Leaves {
            all: made.of(&request.params, request.body.as_ref()),
            path: segments(&request.address),
            path_is: Some(Known::Sent),
            is_sent: true,
            ..Leaves::default()
        }
    }

    /// What this part of it says, the query or the body, where something in it is drawn anew: that is left out, by which two requests that say the
    /// same are one to a reader.
    pub fn undrawn(&self, part: &str) -> Option<Vec<Said<'_>>> {
        let own = || self.all.iter().filter(|leaf| leaf.place.way.part == part);
        let says = own().map(|leaf| {
            let text = leaf.text.as_deref().filter(|_| !leaf.is_drawn);
            (&leaf.place.way, &leaf.place.nth[..], text)
        });
        own().any(|leaf| leaf.is_drawn).then(|| says.collect())
    }

    /// How many fields there are, and how many of them have no value that somebody has: which request says the most.
    pub fn counts(&self) -> (usize, usize) {
        let is_empty = |of: &&Leaf| of.is_made || of.text.as_ref().is_none_or(String::is_empty);
        (self.all.len(), self.all.iter().filter(is_empty).count())
    }
}

fn segments(address: &str) -> Vec<String> {
    let url = Url::parse(address, None);
    let path = url.as_ref().map(|of| of.path().to_owned());
    let path = path.unwrap_or_default();
    path.split('/').skip(1).map(str::to_owned).collect()
}

/// The values of the path's segments that the template of an endpoint has a name for.
pub fn in_path(template: &[Part], members: &[Request<'_>]) -> Vec<FieldValues> {
    let mut all = Vec::new();
    for (at, part) in template.iter().enumerate() {
        let Part::Param {
            before,
            behind,
            name,
            ..
        } = part
        else {
            continue;
        };
        let mut leaves: Vec<(usize, Leaf)> = Vec::new();
        for (member, of) in members {
            let own = of.path.get(at).filter(|_| of.path.len() == template.len());
            let own = own.and_then(|own| own.strip_prefix(&before[..])?.strip_suffix(&behind[..]));
            if let Some((text, known)) = own.zip(of.path_is) {
                let place = Place {
                    way: Way {
                        part: "path",
                        steps: vec![Step::Name(name.clone())],
                    },
                    name: part_name(name),
                    at,
                    nth: vec![0],
                };
                let text = Some(plain_words::decoded(text));
                leaves.push((
                    *member,
                    Leaf {
                        text,
                        ..own_leaf(place, known)
                    },
                ));
            }
        }
        let own: Vec<(usize, &Leaf)> = leaves.iter().map(|(at, of)| (*at, of)).collect();
        all.extend(values(&own, members, &HashMap::new()));
    }
    all
}

/// The fields of the requests of an endpoint, in the order that they come in.
pub fn joined(members: &[Request<'_>]) -> Vec<FieldValues> {
    let mut places: HashMap<&Way, usize> = HashMap::new();
    let mut all: Vec<Vec<(usize, &Leaf)>> = Vec::new();
    for (member, leaves) in members {
        for leaf in &leaves.all {
            let at = *places.entry(&leaf.place.way).or_insert_with(|| {
                all.push(Vec::new());
                all.len() - 1
            });
            all[at].push((*member, leaf));
        }
    }
    let compared = members.iter().flat_map(|(_, of)| &of.compared);
    let mut with: HashMap<&Source, Vec<&str>> = HashMap::new();
    for (source, text) in compared {
        let own = with.entry(source).or_default();
        if own.len() < KEPT && !own.contains(&&text[..]) {
            own.push(text);
        }
    }
    let of = |leaves: Vec<(usize, &Leaf)>| values(&leaves, members, &with);
    all.into_iter().filter_map(of).collect()
}

/// Those of one field, or none where it stands in no request.
fn values(
    leaves: &[(usize, &Leaf)],
    members: &[Request<'_>],
    with: &HashMap<&Source, Vec<&str>>,
) -> Option<FieldValues> {
    let Place { way, name, .. } = leaves.first()?.1.place.clone();
    let mut all: Vec<Value> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    let mut put = |text: &str, known: Known, member: Option<usize>| match places.get(text) {
        Some(at) => {
            let held = &mut all[*at];
            // A request where it is the one that the page's code computes shows it better.
            if known < held.known && member.is_some() {
                held.member = member;
            }
            held.known = held.known.min(known);
        }
        None => {
            places.insert(text.to_owned(), all.len());
            all.push(Value {
                text: text.to_owned(),
                known,
                member,
            });
        }
    };
    for (member, leaf) in leaves {
        let is_text = |text: &&String| {
            !leaf.is_made && leaf.known != Known::Example && !NO_VALUES.contains(&&text[..])
        };
        if let Some(text) = leaf.text.as_ref().filter(is_text) {
            // A request shows the value that it has now.
            put(text, leaf.known, (!leaf.is_earlier).then_some(*member));
        }
    }
    for (options, _) in leaves.iter().filter_map(|(_, leaf)| leaf.offers.as_ref()) {
        for option in options {
            put(option, Known::Offered, None);
        }
    }
    let sources: Vec<&Source> = { leaves.iter() }
        .filter_map(|(_, leaf)| leaf.read.as_ref())
        .collect();
    for text in sources
        .iter()
        .filter_map(|source| with.get(source))
        .flatten()
    {
        put(text, Known::Compared, None);
    }
    // Of those that a path put together, or went on with where others may stand, one is as good an example as another.
    let is_example = |leaf: &&(usize, &Leaf)| {
        let is_text = |text: &String| !text.is_empty() && !NO_VALUES.contains(&&text[..]);
        leaf.1.known == Known::Example
            && !leaf.1.is_made
            && leaf.1.text.as_ref().is_some_and(is_text)
    };
    if let Some((member, leaf)) = leaves.iter().find(is_example) {
        let text = leaf.text.as_ref().expect("it has one");
        put(text, Known::Example, Some(*member));
    }
    // In the order that the page's code asks for them, and one that says nothing last.
    let mut asked: HashMap<&str, usize> = HashMap::new();
    for text in sources
        .iter()
        .filter_map(|source| with.get(source))
        .flatten()
    {
        let next = asked.len();
        asked.entry(text).or_insert(next);
    }
    let place = |of: &Value| asked.get(&of.text[..]).copied().unwrap_or(asked.len());
    all.sort_by_key(|of| (of.text.is_empty(), of.known, place(of)));
    let whole = is_whole(leaves, members);
    Some(FieldValues {
        way,
        name,
        values: all,
        whole,
        is_list: leaves.iter().any(|(_, of)| of.place.nth.last() > Some(&0)),
    })
}

fn is_whole(leaves: &[(usize, &Leaf)], members: &[Request<'_>]) -> Whole {
    let mut pages = HashSet::new();
    let mut known: HashSet<&str> = HashSet::new();
    let records: HashMap<usize, &Leaves> = { members.iter() }
        .filter(|(_, of)| !of.is_sent)
        .copied()
        .collect();
    for (member, leaf) in leaves {
        let Some(of) = records.get(member) else {
            continue;
        };
        match &leaf.offers {
            // The control has no other.
            Some((options, false)) => known.extend(options.iter().map(String::as_str)),
            _ => {
                let is_known = leaf.known == Known::Computed && !leaf.is_count && !of.is_cut;
                let (Some(text), Some(page), true) = (&leaf.text, of.page, is_known) else {
                    return Whole::Not;
                };
                known.insert(text);
                pages.insert(page);
            }
        }
    }
    // What the page sent and no path computes says that there are others.
    let is_known = |of: &Leaf| {
        of.text
            .as_ref()
            .is_some_and(|text| known.contains(&text[..]))
    };
    let mut sent = leaves
        .iter()
        .filter(|(member, _)| !records.contains_key(member));
    match (
        known.is_empty() || !sent.all(|(_, of)| is_known(of)),
        pages.is_empty(),
    ) {
        (true, _) => Whole::Not,
        (_, true) => Whole::Is,
        _ => Whole::Once(pages),
    }
}

/// So many comparisons of two values are made for one detail at the most, since a page chooses how many there are.
pub const COMPARED: usize = 1 << 20;

/// What stands beside a field in a request: the name and the text of each other one, None where it has several or none.
type Beside<'l> = HashMap<&'l Way, (&'l str, Option<&'l str>)>;

/// What each value of a field brings along: the other fields that have one text in each request with it, and lack that in some other request
/// where the field stands, each by its name. Of an item of a list they are those of the same item. None is told where there is too much to look
/// at.
pub fn brings(
    members: &[Request<'_>],
    of: &FieldValues,
    left: &Cell<usize>,
) -> Vec<Vec<(String, String)>> {
    let is_in = |one: &Place, other: &Place| {
        let steps = one.way.steps.iter().zip(&other.way.steps);
        let nth = one.nth.iter().zip(&other.nth);
        let mut same = steps.zip(nth).take_while(|((a, b), _)| a == b);
        one.way.part != other.way.part || same.all(|(_, (a, b))| a == b)
    };
    // Of each request where the field stands, its text and what is beside it.
    let mut beside: Vec<(Option<&str>, Beside<'_>)> = Vec::new();
    for (_, leaves) in members {
        let is_now = |leaf: &&Leaf| !leaf.is_earlier;
        let own = leaves.all.iter().filter(is_now);
        for own in own.filter(|leaf| leaf.place.way == of.way) {
            let Some(rest) = left.get().checked_sub(leaves.all.len()) else {
                return Vec::new();
            };
            left.set(rest);
            let mut texts: Beside<'_> = HashMap::new();
            let others = leaves.all.iter().filter(is_now);
            let others = others.filter(|other| other.place.way != of.way);
            for other in others.filter(|other| is_in(&own.place, &other.place)) {
                let text = other.text.as_deref();
                let text = text.filter(|_| other.known <= Known::Computed);
                let place = &other.place;
                let held = texts.entry(&place.way).or_insert((&place.name, text));
                if held.1 != text {
                    held.1 = None;
                }
            }
            // What stands for a text led the path nowhere.
            let text = own.text.as_deref().filter(|_| !own.is_stand);
            beside.push((text, texts));
        }
    }
    let of_value = |value: &Value| {
        let own: Vec<_> = { beside.iter() }
            .filter(|(text, _)| *text == Some(&value.text[..]))
            .collect();
        let Some((_, first)) = own.first() else {
            return Vec::new();
        };
        let mut all = Vec::new();
        for (way, (name, text)) in first {
            let Some(text) = text else { continue };
            let has = |(_, texts): &(Option<&str>, Beside<'_>)| {
                texts.get(way).is_some_and(|(_, own)| *own == Some(*text))
            };
            if own.iter().all(|of| has(of)) && !beside.iter().all(has) {
                all.push(((*name).to_owned(), (*text).to_owned()));
            }
        }
        all.sort();
        all
    };
    // Each value is held against each request.
    match left
        .get()
        .checked_sub(beside.len().saturating_mul(of.values.len()))
    {
        None => Vec::new(),
        Some(rest) => {
            left.set(rest);
            of.values.iter().map(of_value).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record_detail::{tests_row, tests_unknown};
    use apiclient_view::asked::{From, Question};
    use apiclient_view::body::{Encoding, Leaf as ViewLeaf, WireKind};
    use apiclient_view::surface::MadeBy;
    use apiclient_zone::sent_body;

    /// A record of page 1 with this body.
    fn json(body: &str) -> ApiRow {
        let mut words: Vec<String> = Vec::new();
        for of in body.split(|c: char| !c.is_ascii_alphanumeric()) {
            words.push(of.to_owned());
        }
        ApiRow {
            written: words,
            params: Vec::new(),
            body: Some(sent_body::read(Some("application/json"), body.as_bytes())),
            made: Some(MadeBy {
                page: 1,
                document: 1,
                record: 0,
            }),
            ..tests_row()
        }
    }

    /// The leaf of that name is read from a member of a reply, which the path was asked these things of.
    fn read(mut row: ApiRow, name: &str, asked: &[(&str, bool)]) -> ApiRow {
        let Some(BodyContent::Composed(of)) = row.body.as_mut().map(|of| &mut of.content) else {
            panic!("it has a structure")
        };
        let is_it = |node: &&mut Node| node.name.as_ref().is_some_and(|own| own.text == name);
        let node = of.nodes.iter_mut().find(is_it).expect("it is there");
        let NodeValue::Leaf(leaf) = &mut node.value else {
            panic!("it is a leaf")
        };
        leaf.spans[0].unknown = Some(tests_unknown(false, "reply 1", &[name]));
        for (text, yes) in asked {
            row.asked = row.asked.with(Question {
                of: vec![From {
                    source: "reply 1".to_owned(),
                    path: vec![name.to_owned()],
                    how: How::Same,
                }],
                example: None,
                what: What::Equals(Words {
                    begin: (*text).to_owned(),
                    length: text.len() as u32,
                    behind: None,
                }),
                yes: *yes,
                is_given: false,
            });
        }
        row
    }

    /// Each field with its values, as `one of` or `for example`, and what they bring along.
    fn said(rows: &[ApiRow]) -> Vec<String> {
        let leaves: Vec<Leaves> = rows.iter().map(Leaves::recorded).collect();
        let requests: Vec<Request<'_>> = leaves.iter().enumerate().collect();
        let done = HashSet::from([1]);
        let left = Cell::new(COMPARED);
        let of = |of: FieldValues| {
            let how = of.how(&done);
            let values = of
                .values
                .iter()
                .map(|of| format!("{} {:?}", of.text, of.known));
            let values: Vec<String> = values.collect();
            let brings = brings(&requests, &of, &left);
            let with = of
                .values
                .iter()
                .zip(brings)
                .filter(|(_, all)| !all.is_empty());
            let with = with.map(|(value, all)| {
                let all = all.iter().map(|(name, text)| format!("{name}={text}"));
                format!(
                    "; {} with {}",
                    value.text,
                    all.collect::<Vec<_>>().join(" ")
                )
            });
            format!(
                "{}: {how} {}{}",
                of.name,
                values.join(", "),
                with.collect::<String>()
            )
        };
        joined(&requests).into_iter().map(of).collect()
    }

    #[test]
    fn a_field_has_the_values_of_all_requests() {
        let owner = read(
            json(r#"{"role":"owner","transfer":true}"#),
            "role",
            &[("owner", true)],
        );
        let admin = [("owner", false), ("admin", true)];
        let admin = read(json(r#"{"role":"admin"}"#), "role", &admin);
        let mut rows = vec![owner, admin];
        assert_eq!(
            said(&rows),
            [
                "role: one of owner Computed, admin Computed; owner with transfer=true",
                "transfer: one of true Computed"
            ]
        );
        // Where a path comes there with any text there may be others, and what the page asks for on it is one.
        let any = [("owner", false), ("admin", false), ("guest", false)];
        rows.push(read(json(r#"{"role":""}"#), "role", &any));
        assert_eq!(
            said(&rows)[0],
            "role: for example owner Computed, admin Computed, guest Compared; owner with transfer=true"
        );
    }

    /// The page's code writes them, and nothing is said of all before the solver is done.
    #[test]
    fn what_no_other_path_has_is_all_once_the_solver_is_done() {
        let rows = [json(r#"{"by":"sms"}"#), json(r#"{"by":"email"}"#)];
        assert_eq!(said(&rows), ["by: one of sms Computed, email Computed"]);
        let leaves = rows.map(|row| Leaves::recorded(&row));
        let all = joined(&[(0, &leaves[0]), (1, &leaves[1])]);
        assert!(!all[0].is_all(&HashSet::from([2])));
        let cut = Leaves {
            is_cut: true,
            ..leaves[1].clone()
        };
        let all = joined(&[(0, &leaves[0]), (1, &cut)]);
        assert!(!all[0].is_all(&HashSet::from([1])));
    }

    /// What the page's code does not name was put together on the path, and one is as good an example as another.
    #[test]
    fn what_a_path_puts_together_is_one_example() {
        let one = |of: &str| ApiRow {
            written: vec!["en".to_owned()],
            ..json(&format!(r#"{{"at":"{of}","in":"en"}}"#))
        };
        let rows = ["1798495200123", "1798495200124"].map(one);
        assert_eq!(
            said(&rows),
            [
                "at: for example 1798495200123 Example",
                "in: one of en Computed"
            ]
        );
    }

    /// The items of a list are of one field each, and one brings along what stands beside it in its own item.
    #[test]
    fn an_item_of_a_list_has_its_own_fields() {
        let rows = [r#"{"do":[{"type":"deny","code":403},{"type":"slow","rate":60}]}"#].map(json);
        assert_eq!(
            said(&rows),
            [
                "do.type: one of deny Computed, slow Computed; deny with do.code=403; slow with do.rate=60",
                "do.code: for example 403 Computed",
                "do.rate: for example 60 Computed",
            ]
        );
    }

    /// `1: "a"`, `2: 1` twice: the fields are told by their numbers, and one that is there twice is a list.
    #[test]
    fn a_message_is_told_by_its_numbers() {
        let of = |texts: &[(u32, &str)]| {
            let mut row = json("{}");
            let node = |depth, wire, value| Node {
                depth,
                name: None,
                wire,
                member: None,
                packed: Vec::new(),
                may_be_text: None,
                value,
                is_open: false,
                submitter: false,
                filename: None,
                content_type: None,
            };
            let field = |(number, text): &(u32, &str)| {
                let wire = Wire::Field {
                    number: *number,
                    kind: WireKind::Varint,
                };
                let leaf = ViewLeaf {
                    kind: LeafKind::Number,
                    example_kind: None,
                    spans: vec![Span::own(*text)],
                    domain: Domain::default(),
                    others: Vec::new(),
                };
                node(1, Some(wire), NodeValue::Leaf(Box::new(leaf)))
            };
            let whole = node(0, None, NodeValue::Message(texts.len()));
            let nodes = std::iter::once(whole).chain(texts.iter().map(field));
            row.written = texts.iter().map(|(_, text)| (*text).to_owned()).collect();
            row.body.as_mut().expect("it has one").content = BodyContent::Composed(Composed {
                encoding: Encoding::Protobuf,
                nodes: nodes.collect(),
            });
            row
        };
        let rows = [
            of(&[(1, "7"), (2, "1"), (2, "3")]),
            of(&[(1, "8"), (2, "1")]),
        ];
        assert_eq!(
            said(&rows),
            [
                "field 1: for example 7 Computed, 8 Computed; 8 with field 2=1",
                "field 2: for example 1 Computed, 3 Computed; 3 with field 1=7",
            ]
        );
    }

    /// A control that takes no other value says itself that there is none.
    #[test]
    fn a_control_offers_its_options() {
        let mut row = read(json(r#"{"role":"viewer"}"#), "role", &[]);
        let Some(BodyContent::Composed(of)) = row.body.as_mut().map(|of| &mut of.content) else {
            panic!("it has a structure")
        };
        let NodeValue::Leaf(leaf) = &mut of.nodes[1].value else {
            panic!("it is a leaf")
        };
        let option = |of: &str| (of.to_owned(), of.to_uppercase());
        leaf.domain.options = ["viewer", "admin"].map(option).to_vec();
        assert_eq!(
            said(&[row.clone()]),
            ["role: one of viewer Offered, admin Offered"]
        );
        let Some(BodyContent::Composed(of)) = row.body.as_mut().map(|of| &mut of.content) else {
            panic!("it has a structure")
        };
        if let NodeValue::Leaf(leaf) = &mut of.nodes[1].value {
            leaf.domain.is_free = true;
        }
        assert_eq!(
            said(&[row]),
            ["role: for example viewer Offered, admin Offered"]
        );
    }
}
