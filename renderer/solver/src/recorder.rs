//! What is said of the requests that the paths of a page make: `record.rs`'s facts, taken from a path at the moment it asks.

use crate::alike::{Alike, folded};
use crate::callers::Callers;
use crate::explorer::{Explorer, Here};
use crate::fact::{self, Asks, Fact, Held, Wanted};
use crate::filled::Lacking;
use crate::groups::Pattern;
use crate::network::Marks;
use crate::nowhere;
use crate::protobuf;
use crate::record::{
    self, At, Body, Bound, Kept, Place, Question, Record, Run, Runs, Source, What, Why,
};
use crate::stands::{self, Argument, Knows};
use crate::structure;
use crate::units::{self, Part, Stretch};
use crate::way::Way;
use renderer_base::{Text, json};
use renderer_content::code::Compare;
use renderer_heap::Value;
use renderer_js::assumed::words;
use renderer_js::reads;
use renderer_js::spot::{Sort, is_of_code};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_page::source::replied_to;
use renderer_page::{Asked, RequestParts as Parts, is_method, name_in};
use renderer_string_domain::{Place as Stands, Test};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::rc::Rc;

/// What the page asks of a parameter by its name, whose value has questions of its own.
const IS_THERE: &str = "is there";
const HAS_VALUE: &str = "has a value";

struct Said {
    /// The number of the record that was said last of it, and what the paths rest on of which one was said.
    number: u32,
    paths: Vec<RestsOn>,
    /// What a request had in the place of a source, by the place of that run among the others.
    texts: HashSet<(usize, String)>,
}

impl Said {
    fn of(number: u32) -> Said {
        Said {
            number,
            paths: Vec::new(),
            texts: HashSet::new(),
        }
    }
}

#[derive(Clone, Copy)]
struct RestsOn {
    marks: Marks,
    /// Whether a value in JSON was made a text there that has none.
    lacks: bool,
    /// Whether it began with a call that nothing in the page was seen to do.
    is_called: bool,
    /// How many of its sources hold another text than on the visit: what one has there is no example where the visit's own leads here too.
    changed: u32,
}

impl RestsOn {
    /// Whether a request of a path that rests on `other` says nothing that one of this has not.
    fn covers(&self, other: &RestsOn) -> bool {
        self.marks.are_of(other.marks)
            && self.lacks <= other.lacks
            && self.is_called <= other.is_called
            && self.changed <= other.changed
    }
}

#[derive(Default)]
pub(crate) struct Recorder {
    /// By what tells the requests of each apart: see `alike.rs`.
    said: HashMap<u64, Said>,
    count: u32,
    /// Where requests went, each with the names in them: see [`Told::names`].
    names: HashSet<(String, String)>,
    questions: Questions,
    /// The record that was said of each `Ask`.
    asked: HashMap<u32, u32>,
}

impl Recorder {
    pub fn record_of(&self, asked: u32) -> Option<u32> {
        self.asked.get(&asked).copied()
    }
}

/// What the path was asked, as it keeps that.
#[derive(Clone)]
enum Kind {
    Text(Rc<Fact>),
    Value(Rc<Wanted>),
}

impl Kind {
    fn number(&self) -> Option<u32> {
        match self {
            Kind::Text(of) => of.number,
            Kind::Value(of) => of.number,
        }
    }

    fn given(&self) -> bool {
        match self {
            Kind::Text(of) => of.given,
            Kind::Value(of) => of.given,
        }
    }

    fn address(&self) -> usize {
        match self {
            Kind::Text(of) => Rc::as_ptr(of).addr(),
            Kind::Value(of) => Rc::as_ptr(of).addr(),
        }
    }
}

/// The questions that were said.
#[derive(Default)]
struct Questions {
    count: u32,
    /// Each by the one before it and by where the path keeps it, which it does for as long as this does.
    known: HashMap<(Option<u32>, usize), (Kind, Rc<Known>)>,
    /// The same by a digest of all that is said of it: a path that was made again keeps its own.
    alike: HashMap<(Option<u32>, u64), Rc<Known>>,
}

struct Known {
    number: u32,
    /// The sources that it is about, and whether as a text or as the JSON that has a value.
    sources: Vec<(Name, bool)>,
    bound: Bound,
}

/// A text whose values from outside are left out.
fn plain(runs: &Runs) -> String {
    let of = |run: &Run| match (&run.text, run.from.is_empty()) {
        (Some(text), true) => text.clone(),
        _ => "{}".to_owned(),
    };
    folded(runs).into_iter().map(of).collect()
}

/// Whether it is the text that a script has for no value, or for an object.
fn is_none(text: &str) -> bool {
    matches!(text, "undefined" | "null" | "NaN" | "[object%20Object]")
}

/// Whether the path of the address has nothing where a value goes: a part that is empty between two others, one that a text has for no value or for
/// an object, or the page's own template with its braces.
///
/// Such a request comes of a path where the value is missing, beside that where it is there. It says no endpoint: on crates.io a third of what was said
/// of its clients had one of these, as `/api/v1/crates//%7Bversion%7D/dependencies`.
fn lacks_value(address: &str) -> bool {
    let path = address.split(['?', '#']).next().unwrap_or_default();
    let path = path.split_once("://").map_or(path, |(_, rest)| rest);
    let mut parts = path.split('/').skip(1).peekable();
    while let Some(part) = parts.next() {
        let is_template = part.starts_with("%7B") && part.ends_with("%7D");
        let is_between = part.is_empty() && parts.peek().is_some();
        if is_between || is_template || part.split(',').any(is_none) {
            return true;
        }
    }
    false
}

/// The members that say which operation of its server a request is for, as host/view/src/endpoint.rs has them.
pub(crate) const OPERATIONS: [&str; 4] = ["operationName", "query", "sha256Hash", "method"];

/// The names of the members of JSON in a text, one text or many: each string before a colon. Of one of the
/// [`OPERATIONS`] the value too.
fn members(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut operation = None;
    let mut rest = text;
    while let Some((before, behind)) = rest.split_once('"') {
        let is_value = before.trim() == ":";
        let mut is_escaped = false;
        let end = behind.find(|c: char| {
            let ends = c == '"' && !is_escaped;
            is_escaped = c == '\\' && !is_escaped;
            ends
        });
        let Some(end) = end else {
            break;
        };
        let string = &behind[..end];
        rest = &behind[end + 1..];
        if rest.trim_start().starts_with(':') {
            operation = OPERATIONS.contains(&string).then_some(string);
            found.push(string.to_owned());
        } else if let Some(of) = operation.take().filter(|_| is_value) {
            found.push(format!("{of}={string}"));
        }
    }
    found
}

fn spelled(runs: Vec<Run<Text>>) -> Runs {
    let spelled = |run: Run<Text>| Run {
        text: run.text.map(|text| text.to_string()),
        from: run.from,
    };
    runs.into_iter().map(spelled).collect()
}

/// How many of the replies that were made up a record names, the last first.
const MADE_SAID: usize = 16;

/// The sources that a record names, in the order in which it does.
struct Named<'w> {
    store: &'w Store,
    way: &'w Way,
    names: Vec<Name>,
    /// Those of which it names units, and not only values in JSON.
    whole: HashSet<Name>,
    /// What was asked of them.
    bounds: HashMap<Name, Bound>,
    /// Whether one of the values in JSON is not there.
    lacks: bool,
    /// Where each source that is a value in JSON stands in the one that has it: a text may have thousands of them, and each fact about it.
    inside: HashMap<Name, Option<Rc<Inside>>>,
    /// Of each run without a text that is of one source, that one, by where it is from.
    holes: HashMap<Vec<Place>, Name>,
}

/// The texts of a request, each with where its parts are from.
struct Told<'w> {
    named: Named<'w>,
    method: Runs,
    address: Runs,
    headers: Vec<(String, Runs)>,
    body: Option<Body>,
    /// Of a body with parts the text of each that the path has.
    texts: Option<Vec<Option<String>>>,
    is_page: bool,
    /// The path has no method for it, or no name for one of its headers. What such a word is says no other place of the run, so it does not go.
    is_nameless: bool,
    has_method: bool,
    /// The function that was called, where the request does not say of itself where it goes: see `nowhere.rs`.
    client: Option<String>,
    /// Which of its headers nobody gave the name of.
    open_names: Vec<usize>,
}

impl<'w> Told<'w> {
    /// Whether a service worker of this scope asks for the address of a request that a path had it hear, which says nothing of the site.
    fn passes_on(&self, scope: &str) -> bool {
        let Some((front, rest)) = self.address.split_first() else {
            return false;
        };
        let sources = self.named.sources();
        let is_its = |place: &Place| {
            place.kept == Kept::Same && sources[place.source as usize].name.starts_with("request ")
        };
        let is_heard = |run: &Run| !run.from.is_empty() && run.from.iter().all(is_its);
        front.from.is_empty() && front.text.as_deref() == Some(scope) && rest.iter().all(is_heard)
    }

    /// Where the request goes, without its parameters, and the names of these, of its headers and of the members of its body: what it says of
    /// the API beside its values.
    fn names(&self) -> (String, Vec<String>) {
        let address = plain(&self.address);
        let address = address.split('#').next().unwrap_or_default();
        let (path, query) = address.split_once('?').unwrap_or((address, ""));
        let name = |pair: &str| pair.split('=').next().unwrap_or_default().to_owned();
        let mut all: Vec<String> = query.split('&').map(name).collect();
        let headers = self.headers.iter();
        all.extend(headers.map(|(name, _)| name.to_ascii_lowercase()));
        match &self.body {
            Some(Body::Text { runs, .. }) => all.extend(members(&plain(runs))),
            Some(Body::Form { entries, .. }) => {
                all.extend(entries.iter().map(|entry| plain(&entry.name)));
            }
            Some(Body::Json { nodes, .. }) => {
                for node in nodes {
                    let Some(name) = node.name.as_ref().map(plain) else {
                        continue;
                    };
                    if let record::Value::Leaf { runs, .. } = &node.value
                        && OPERATIONS.contains(&&name[..])
                    {
                        all.push(format!("{name}={}", plain(runs)));
                    }
                    all.push(name);
                }
            }
            _ => {}
        }
        (format!("{} {path}", plain(&self.method)), all)
    }

    /// What stands in the places of its sources, where the page read that there on the visit or compared it: for a value in JSON a run has a
    /// text only then, and any other source is asked.
    fn found(&self) -> Vec<(usize, String)> {
        let headers = self.headers.iter().map(|(_, runs)| runs);
        let texts = [&self.method, &self.address].into_iter().chain(headers);
        let texts = texts.chain(match &self.body {
            Some(Body::Text { runs, .. }) => Some(runs),
            _ => None,
        });
        let is_asked = |place: &Place| {
            let of = self
                .named
                .way
                .source(self.named.names[place.source as usize]);
            place.path.is_some() || of.is_some_and(|of| of.is_sought)
        };
        let found = texts.flatten().enumerate();
        let found = found.filter(|(_, run)| run.from.iter().any(is_asked));
        found
            .filter_map(|(at, run)| Some((at, run.text.clone()?)))
            .collect()
    }

    /// The digest of what it has in common with others that are one record with it.
    fn alike(&self) -> u64 {
        let of = &self.named;
        let names = of.names.iter().map(|name| of.store.text(*name).to_string());
        let mut alike = Alike::new(of.store, names);
        if let Some(client) = &self.client {
            alike.says(("a client", client));
            return alike.digest();
        }
        alike.says(self.is_page);
        alike.method(&self.method);
        alike.address(&self.address);
        for (at, (name, runs)) in self.headers.iter().enumerate() {
            let is_given = !self.open_names.contains(&at);
            alike.header(is_given.then_some(name), runs);
        }
        if let Some(body) = &self.body {
            alike.body(body);
        }
        alike.digest()
    }

    /// The same with its body read as what its type says it is.
    fn structured(mut self, way: &Way) -> Told<'w> {
        let texts = self.texts.take();
        let body = self.body.take().map(|body| match body {
            Body::Text { kind, runs } => {
                let is_wire = protobuf::form_of(&kind).is_some();
                let bytes = texts.as_deref().or(is_wire.then_some(&[]));
                structure::read(kind, runs, bytes)
            }
            body => body,
        });
        self.body =
            body.map(|body| structure::with_open(self.named.store, body, &self.named.names, way));
        self
    }
}

/// Where a value in JSON stands in what the page read.
struct Inside {
    source: Name,
    path: String,
    value: Range<u32>,
    /// Whether the units between its quotes are those of the text that it is.
    is_plain: bool,
    /// Whether the JSON was computed of what the source holds.
    is_made: bool,
    is_given: bool,
    is_absent: bool,
}

/// A stretch of a source that the page read, and the value in JSON that it is.
struct Read {
    of: Stretch,
    path: Option<String>,
    /// Whether nothing but the solver gave the value: neither the visit nor a comparison of the page has it.
    is_built: bool,
    /// Whether no value stands there.
    is_absent: bool,
}

impl<'w> Named<'w> {
    fn of(store: &'w Store, way: &'w Way) -> Named<'w> {
        Named {
            store,
            way,
            names: Vec::new(),
            whole: HashSet::new(),
            bounds: HashMap::new(),
            lacks: false,
            inside: HashMap::new(),
            holes: HashMap::new(),
        }
    }

    /// Its place among those that are named.
    fn name(&mut self, name: Name) -> u32 {
        let known = self.names.iter().position(|of| *of == name);
        let known = known.unwrap_or_else(|| {
            self.names.push(name);
            self.names.len() - 1
        });
        known as u32
    }

    fn place(&mut self, of: &Read) -> Place {
        let (source, path) = (of.of.source, of.path.clone());
        let known = self.name(source);
        if path.is_none() {
            self.whole.insert(source);
        }
        Place {
            source: known,
            from: of.of.units.start,
            to: of.of.units.end,
            kept: of.of.kept,
            path,
        }
    }

    /// Where the stretch stands in what the page read.
    fn read(&mut self, of: &Stretch) -> Read {
        let (mut of, mut path) = (of.clone(), None);
        let (mut is_built, mut is_absent) = (false, false);
        while let Some(inside) = self.inside(of.source) {
            is_built |= !inside.is_given;
            is_absent |= inside.is_absent;
            // A string without escapes has the units themselves between its quotes.
            of.units = if inside.is_plain && of.kept != Kept::Made {
                let begin = inside.value.start + 1;
                begin + of.units.start..begin + of.units.end
            } else {
                of.kept = of.kept.max(Kept::Decoded);
                inside.value.clone()
            };
            if inside.is_made {
                of.kept = of.kept.max(Kept::Decoded);
            }
            of.source = inside.source;
            path = path.or_else(|| Some(inside.path.clone()));
        }
        let at = path.as_deref().unwrap_or_default();
        if is_built && self.way.composing.is_set(of.source, at) {
            is_built = false;
        }
        // Of the whole text of a reply that was made up, nothing is anybody's but what the page asked for.
        let whole = self.way.source(of.source).filter(|_| path.is_none());
        is_built |= whole.is_some_and(|whole| whole.is_made && !whole.is_sought);
        Read {
            of,
            path,
            is_built,
            is_absent,
        }
    }

    /// `None` for a source that the page read itself, and for a value of JSON that was computed of none, which is all that is known of
    /// where it is from.
    fn inside(&mut self, name: Name) -> Option<Rc<Inside>> {
        if let Some(known) = self.inside.get(&name) {
            return known.clone();
        }
        let find = || {
            let of = self.way.source(name)?;
            let within = of.within.as_ref()?;
            let source = within.sources().next()?;
            let json = self.way.made(&within.steps).unwrap_or_default();
            let value = json::at(&json, &within.pointer);
            let is_absent = value.is_none();
            let value = value.unwrap_or(0..0);
            let is_text = json.get(value.start) == Some(&u16::from(b'"'));
            Some(Rc::new(Inside {
                source,
                path: within.pointer.clone(),
                is_plain: is_text && value.len() == of.held.len() + 2,
                value: value.start as u32..value.end as u32,
                is_made: within.steps.len() > 1,
                is_given: self.is_given(within),
                is_absent,
            }))
        };
        let inside = find();
        self.inside.insert(name, inside.clone());
        inside
    }

    /// Whether the visit has the value too, or the page compared it with this one.
    fn is_given(&self, value: &Held) -> bool {
        let of = |json: Option<Vec<u16>>| {
            let json = json?;
            json::at(&json, &value.pointer).map(|of| json[of].to_vec())
        };
        let mut from = value.sources().filter_map(|name| self.way.source(name));
        let is_made = from.any(|of| of.is_made);
        let is = of(self.way.made(&value.steps));
        if !is_made && is == of(self.way.made_on_visit(&value.steps)) {
            return true;
        }
        let of = self.way.source(value.name);
        of.is_some_and(|of| of.is_sought) || self.way.found.get(value.name.0).is_some()
    }

    fn runs(&mut self, parts: Vec<Part>) -> Vec<Run<Text>> {
        let run = |part: Part| {
            let read: Vec<Read> = part.from.iter().map(|of| self.read(of)).collect();
            let is_absent = read.iter().any(|of| of.is_absent);
            self.lacks |= is_absent;
            let is_built = is_absent || read.iter().any(|of| of.is_built);
            let text = part.text.filter(|_| !is_built);
            let from: Vec<Place> = read.iter().map(|of| self.place(of)).collect();
            if let ([of], None) = (&part.from[..], &text) {
                self.holes.insert(from.clone(), of.source);
            }
            Run { text, from }
        };
        parts.into_iter().map(run).collect()
    }

    /// Says of each place in the page's query which parameter it is in the value of: `named` where the question itself asks for one.
    fn at_parameters(&self, mut runs: Vec<Run<Text>>, named: Option<String>) -> Vec<Run<Text>> {
        for place in runs.iter_mut().flat_map(|run| &mut run.from) {
            let source = self.names[place.source as usize];
            let is_query = || self.store.text(source).to_string() == "location.search";
            let own = named.clone().or_else(|| {
                let held = &self.way.source(source).filter(|_| is_query())?.held;
                let before: Vec<u16> = held.units().take(place.from as usize).collect();
                let is_end = |unit: &u16| b"?&".map(u16::from).contains(unit);
                let begin = before.iter().rposition(is_end)? + 1;
                let pair = String::from_utf16_lossy(&before[begin..]);
                Some(pair.split_once('=')?.0.to_owned())
            });
            let pointer = |name: String| format!("/{}", name.replace('~', "~0").replace('/', "~1"));
            place.path = place.path.take().or(own.map(pointer));
        }
        runs
    }

    /// What the question is about, and what it asks.
    fn asked(&mut self, of: &Kind) -> (Vec<Run<Text>>, What) {
        let of = match of {
            Kind::Text(fact) => {
                let held = |name| self.way.source(name).map(|of| of.held.clone());
                let parts = units::of_steps(&fact.steps, &held);
                let runs = self.runs(parts);
                let named = fact.pattern.as_ref();
                let named = named.and_then(|of| name_in(&of.source.to_string()));
                return (self.at_parameters(runs, named), what(self.store, fact));
            }
            Kind::Value(of) => of,
        };
        let from = Stretch {
            source: of.held.name,
            units: 0..0,
            kept: Kept::Made,
        };
        let parts = vec![Part {
            text: of.is.clone(),
            from: vec![from],
        }];
        (self.runs(parts), what_of_value(&of.what))
    }

    /// The names that it has now, from this one on.
    fn takes(&mut self, known: &Known) {
        for (name, is_whole) in &known.sources {
            self.name(*name);
            if *is_whole {
                self.whole.insert(*name);
            }
            let bound = self.bounds.entry(*name).or_insert(Bound::Nothing);
            *bound = known.bound.max(*bound);
        }
    }

    fn text(&self, name: Name) -> Option<Text> {
        let of = self.way.source(name).expect("a path has read its sources");
        let is_known = !of.is_made || self.whole.contains(&name);
        is_known.then(|| of.held.clone())
    }

    fn sources(&self) -> Vec<Source> {
        let sources = self.names.iter().map(|name| {
            let of = self.way.source(*name).expect("a path has read its sources");
            let texts = self.text(*name);
            let texts = texts.map(|held| (of.visit.clone(), held));
            Source {
                name: self.store.text(*name).to_string(),
                class: of.class,
                is_visits: of.held == of.visit,
                texts,
                bound: *self.bounds.get(name).unwrap_or(&Bound::Nothing),
                reply_to: None,
                offers: None,
            }
        });
        sources.collect()
    }
}

impl Questions {
    /// What is kept of it, and the question itself where it was not said behind this one.
    fn of(
        &mut self,
        named: &mut Named<'_>,
        before: Option<u32>,
        of: Kind,
    ) -> (Rc<Known>, Option<Question>) {
        let at = (before, of.address());
        if let Some((_, known)) = self.known.get(&at) {
            return (known.clone(), None);
        }
        let mut own = Named::of(named.store, named.way);
        own.inside = std::mem::take(&mut named.inside);
        let (about, what) = own.asked(&of);
        named.inside = std::mem::take(&mut own.inside);
        let yes = match &of {
            Kind::Text(of) => of.yes,
            Kind::Value(of) => of.yes,
        };
        let digest = {
            let mut hasher = DefaultHasher::new();
            (&own.names, &about, yes, of.given()).hash(&mut hasher);
            what.hash(&mut hasher);
            hasher.finish()
        };
        if let Some(known) = self.alike.get(&(before, digest)) {
            let known = known.clone();
            self.known.insert(at, (of, known.clone()));
            return (known, None);
        }
        let known = Rc::new(Known {
            number: self.count,
            sources: (own.names.iter())
                .map(|name| (*name, own.whole.contains(name)))
                .collect(),
            bound: match (&what, yes) {
                (What::Equals(_), true) => Bound::Exact,
                _ => Bound::Something,
            },
        });
        self.count += 1;
        let sources = own.names.iter();
        let sources = sources.map(|name| (own.store.text(*name).to_string(), own.text(*name)));
        let question = Question {
            number: known.number,
            before,
            sources: sources.collect(),
            of: about,
            what,
            yes,
            given: of.given(),
        };
        self.alike.insert((before, digest), known.clone());
        self.known.insert(at, (of, known.clone()));
        (known, Some(question))
    }
}

impl Hash for What {
    fn hash<H: Hasher>(&self, state: &mut H) {
        std::mem::discriminant(self).hash(state);
        match self {
            What::Equals(text) => text.hash(state),
            What::Has { text, at } => (text, at).hash(state),
            What::Length { least, most } => (least, most).hash(state),
            What::Number {
                least,
                most,
                with_least,
                with_most,
            } => (least.to_bits(), most.to_bits(), with_least, with_most).hash(state),
            What::Matches { pattern, flags } => (pattern, flags).hash(state),
            What::Json => {}
            What::Other(words) => words.hash(state),
        }
    }
}

fn what(store: &Store, fact: &Fact) -> What {
    if let Some(Pattern { number, .. }) = fact.pattern.as_deref() {
        if *number == reads::spells(store) {
            return What::Other("it has a decoding, as decodeURIComponent reads it".to_owned());
        }
        let of = store.pattern(*number);
        if name_in(&store.text(of.source).to_string()).is_some() {
            let said = if of.group == 0 { IS_THERE } else { HAS_VALUE };
            return What::Other(said.to_owned());
        }
        let [source, flags] = [of.source, of.flags].map(|name| store.text(name));
        return match of.group {
            0 => What::Matches {
                pattern: source.clone(),
                flags: flags.to_string(),
            },
            group => What::Other(format!(
                "a match of /{source}/{flags} has its group {group}"
            )),
        };
    }
    match &fact.test {
        Test::Equal(text) => What::Equals(text.clone()),
        Test::Holds { text, place } => {
            let at = match place {
                Stands::At(0) => At::Start,
                Stands::First {
                    from: 0, most: 0, ..
                } => At::Start,
                Stands::End => At::End,
                Stands::First {
                    from: 0,
                    least: 0,
                    most: u32::MAX,
                } => At::Somewhere,
                Stands::First { least, most, .. } | Stands::Last { least, most, .. } => {
                    let until = match most {
                        &u32::MAX => String::new(),
                        most => format!(" and at {most} at the latest"),
                    };
                    let text = text.to_string();
                    return What::Other(format!("it has {text:?} at {least} or later{until}"));
                }
                Stands::At(at) => {
                    return What::Other(format!("it has {:?} at {at}", text.to_string()));
                }
            };
            What::Has {
                text: text.clone(),
                at,
            }
        }
        Test::Length { least, most } => What::Length {
            least: *least,
            most: *most,
        },
        Test::Number { interval, .. } => What::Number {
            least: interval.low,
            most: interval.high,
            with_least: interval.low_in,
            with_most: interval.high_in,
        },
        Test::Json => What::Json,
        Test::Unit { index, .. } => What::Other(format!("its unit at {index} is one of a set")),
        Test::Pattern(_) => unreachable!("a question about a pattern has its number"),
    }
}

fn what_of_value(what: &Asks) -> What {
    let words = match what {
        Asks::Truth => "counts as true".to_owned(),
        Asks::Nullish => "is null or undefined".to_owned(),
        Asks::Is(sort) => match sort {
            Sort::Text => "is a text",
            Sort::Number => "is a number",
            Sort::Boolean => "is true or false",
            Sort::Nothing => "is undefined",
            Sort::Object => "is an object, a list or null",
            Sort::List => "is a list",
            Sort::Members => "is an object with members",
        }
        .to_owned(),
        Asks::Compare(compare, with) => {
            let with = with
                .as_ref()
                .map_or("undefined".to_owned(), ToString::to_string);
            let than = match compare {
                Compare::Less => "is less than",
                Compare::LessEqual => "is at most",
                Compare::Greater => "is more than",
                Compare::GreaterEqual => "is at least",
                Compare::Equal | Compare::StrictEqual => "is",
                Compare::NotEqual | Compare::StrictNotEqual => "is not",
            };
            format!("{than} {with}")
        }
    };
    What::Other(words)
}

/// What the path knows of a run without a text.
fn knows(named: &Named<'_>, values: &stands::Values<'_>, callers: &Callers, run: &Run) -> Knows {
    let mut of = match named.holes.get(&run.from) {
        Some(name) => stands::knows(named.way, values, *name),
        None => Knows::default(),
    };
    let [place] = &run.from[..] else {
        return of;
    };
    let Some(pointer) = &place.path else {
        return of;
    };
    let (store, source) = (named.store, named.names[place.source as usize]);
    let called = named.way.called().filter(|of| of.source == source);
    let Some(called) = called else {
        let parts = pointer.rsplit('/').filter(|part| !part.is_empty());
        let mut names = parts.skip_while(|part| part.parse::<u32>().is_ok());
        of.called = names.next().map(str::to_owned);
        return of;
    };
    let parameter = stands::parameter(store, callers, called.code(), pointer);
    of.called = parameter.called;
    of.owner = parameter.owner;
    let words = || called.words(store);
    of.argument = Some(Argument {
        code: called.code(),
        pointer: pointer.clone(),
        words: words(),
    });
    let default = parameter.default;
    let default = default.map(|(kind, text)| (kind, text, Why::Page(words())));
    let given = parameter.given;
    let given = given.map(|(kind, text)| (kind, text, Why::Page(format!("a call of {}", words()))));
    of.asked = of.asked.or(default).or(given);
    of
}

impl Explorer<'_> {
    /// The address and the headers of what the path asks for, if it has no value for a part of them, the address has a word for none, or nobody gave
    /// its method.
    pub(crate) fn told_lacking(&self, here: &Here, asked: Asked) -> Option<Lacking> {
        let (store, mem) = (self.store, &self.world.mem);
        let parts = self.pages.parts(&self.world, asked);
        let headers = parts
            .headers
            .iter()
            .flat_map(|(name, value)| [*name, *value]);
        let texts = [parts.method, parts.address];
        let mut all = texts.into_iter().chain(headers);
        let has_parts = all.any(|v| text::has_parts(store, mem, v));
        let of = |v: Value| text::whole(store, mem, v).to_string();
        let has_no_name = parts.headers.iter().any(|(name, _)| is_none(&of(*name)));
        if !has_parts && !has_no_name && !lacks_value(&of(parts.address)) {
            return None;
        }
        let (way, parts, made) = self.reads_request(here, asked);
        let Told {
            address,
            headers,
            is_nameless,
            ..
        } = self.told(&way, parts, &made);
        let runs = headers.iter().map(|(_, runs)| runs).chain([&address]);
        let has_none = runs.flatten().any(|run| run.text.is_none());
        let is_lacking = is_nameless || has_none || lacks_value(&plain(&address));
        is_lacking.then_some(Lacking { address, headers })
    }

    /// The number of the record that says the request of this entry.
    pub(crate) fn recorded(&self, entry: u32) -> Option<u32> {
        self.recorder.record_of(entry)
    }

    /// Says the request that the path asks for, unless one like it was said: then only where a source has a text in it that it had in none
    /// before, and the page asked for it. That is another example of the one that was said. One is said again of a path that needed less for it.
    /// `number` is that of the `Ask`. Whether it goes where none went, or has a name that none had there.
    ///
    /// Nothing is said where the person's visit is the one path: who runs that sees each request go, and the renderer that solves the page says them.
    ///
    /// Residual: a script's place in the code is not said. It comes with the interpreter's own knowledge of where a call stands;
    /// until then `Record::at` is none.
    pub(crate) fn record(&mut self, here: &Here, asked: Asked, number: Option<u32>) -> bool {
        if here.attack().is_some() || self.person.is_some() {
            // The texts of an attack are markup, and what they lead to was asked for before.
            return false;
        }
        let (way, parts, made) = self.reads_request(here, asked);
        let way = &way;
        let told = self.told(way, parts, &made);
        if (self.scope.as_ref()).is_some_and(|scope| told.passes_on(scope)) {
            return false;
        }
        let is_forced = way.called().is_some() || Marks::of(way).forced;
        if is_forced && lacks_value(&plain(&told.address)) {
            return false;
        }
        // The one that a call goes to by the name of the member alone may be another's: this has something else where that takes a method.
        let is_guess = way.called().is_some_and(|of| of.inside.is_some());
        if is_guess && !told.has_method {
            return false;
        }
        let found = told.found();
        let told = told.structured(way);
        // The one place in the code that sends whatever it is given is one record at the most, and none where nothing at all is known.
        let is_nothing =
            told.client.is_some() && nowhere::says_nothing(&told.address, told.body.as_ref());
        let alike = told.alike();
        let rests = RestsOn {
            marks: Marks::of(way),
            lacks: told.named.lacks,
            is_called: way.called().is_some(),
            changed: way.sources.count_changed(),
        };
        let next = self.recorder.count;
        let said = self.recorder.said.entry(alike).or_insert(Said::of(next));
        let mut is_new = false;
        for of in found {
            is_new |= said.texts.insert(of);
        }
        let number_said = number.filter(|_| !is_nothing);
        if let Some(number) = number_said {
            self.recorder.asked.insert(number, said.number);
        }
        if said.paths.iter().any(|of| of.covers(&rests)) {
            if is_new && !is_nothing {
                let example_of = Some(said.number);
                self.recorder.count += 1;
                let record = Record {
                    example_of,
                    ..self.states(way, told, (next, number), true)
                };
                self.keeps_recipe(here, asked, &record);
                self.records.push(record);
            }
            return false;
        }
        said.paths.push(rests);
        said.number = next;
        self.recorder.count += 1;
        let (to, all) = told.names();
        let known = &mut self.recorder.names;
        let mut brings = false;
        for name in all {
            brings |= known.insert((to.clone(), name));
        }
        if is_nothing {
            let record = self.states(way, told, (next, number), false);
            if let Some(called) = here.way.called().cloned() {
                self.asks_callers(&called, &record);
            }
            return brings;
        }
        if let Some(number) = number {
            self.recorder.asked.insert(number, next);
        }
        let held = number.filter(|entry| self.network.is_held(*entry));
        let held = held.filter(|_| !told.is_nameless).map(|entry| {
            let (address, headers) = (told.address.clone(), told.headers.clone());
            (entry, Lacking { address, headers })
        });
        let mut record = self.states(way, told, (next, number), true);
        record.is_page |= self.is_of_link(&record);
        self.keeps_recipe(here, asked, &record);
        if let Some((held, asked)) = held {
            self.may_fill(&record, held, asked);
        }
        if let Some(called) = here.way.called().cloned() {
            self.asks_callers(&called, &record);
        }
        self.records.push(record);
        brings
    }

    /// Whether the request is for a page that a link of this one leads to, to be shown by a script: the address is the link's, and the type that it asks
    /// for (RFC 9110 §12.5.1 Accept) is neither JSON nor any.
    ///
    /// A heuristic. linear.app asks so for 24 of its pages, as each page with the App Router of Next.js does for the links in view (`text/x-component`),
    /// and a person took these for calls of an API.
    fn is_of_link(&self, record: &Record) -> bool {
        let text = |runs: &Runs| {
            runs.iter()
                .map(|run| run.text.as_deref())
                .collect::<Option<String>>()
        };
        let mut headers = record.headers.iter();
        let accept = headers.find(|(name, _)| name.eq_ignore_ascii_case("accept"));
        let accept = accept.and_then(|(_, runs)| text(runs));
        let is_view =
            accept.is_some_and(|accept| !accept.contains("json") && !accept.contains("*/*"));
        if !is_view || record.body.is_some() || text(&record.method).as_deref() != Some("GET") {
            return false;
        }
        let to = text(&record.address).and_then(|to| url::Url::parse(&to, None));
        to.is_some_and(|to| self.pages.links_to(&self.world, &to))
    }

    /// The number of the record that the request has.
    pub(crate) fn number_of(&self, here: &Here, asked: Asked) -> Option<u32> {
        let (way, parts, made) = self.reads_request(here, asked);
        let alike = self.told(&way, parts, &made).structured(&way).alike();
        self.recorder.said.get(&alike).map(|said| said.number)
    }

    /// What the path was asked, each said unless it was: the number of the last, and how many of the answers were given.
    fn chain(&mut self, named: &mut Named<'_>, way: &Way) -> (Option<u32>, u32) {
        let facts = way.sources.iter().flat_map(|of| of.facts.iter());
        let facts = facts.map(|fact| Kind::Text(fact.clone()));
        let values = way.values.iter().map(|of| Kind::Value(of.clone()));
        let mut asked: Vec<Kind> = facts.chain(values).collect();
        asked.retain(|of| matches!(of, Kind::Value(_)) || of.number().is_some());
        asked.sort_by_key(Kind::number);
        // A fact about two sources is in the list of each.
        asked.dedup_by(|a, b| a.address() == b.address());
        let given = asked.iter().filter(|of| of.given()).count() as u32;
        let mut needs = None;
        for of in asked {
            let (known, new) = self.recorder.questions.of(named, needs, of);
            self.questions.extend(new);
            named.takes(&known);
            needs = Some(known.number);
        }
        (needs, given)
    }

    /// Says what the path was asked: the number of the last question.
    pub(crate) fn says_questions(&mut self, way: &Way) -> Option<u32> {
        let way = way.with_values();
        let mut named = Named::of(self.store, &way);
        self.chain(&mut named, &way).0
    }

    /// The request that the path asks for, whatever was said before, and nothing is learned of it.
    pub(crate) fn states_again(&mut self, here: &Here, asked: Asked) -> Record {
        let (way, parts, made) = self.reads_request(here, asked);
        let told = self.told(&way, parts, &made).structured(&way);
        let next = self.recorder.count;
        self.recorder.count += 1;
        self.states(&way, told, (next, None), false)
    }

    /// The path with the values in JSON that the texts of the request are made of as sources, and what each of these texts is made of.
    fn reads_request(&self, here: &Here, asked: Asked) -> (Way, Parts, HashMap<Value, Vec<Part>>) {
        let (store, mem) = (self.store, &self.world.mem);
        let parts = self.pages.parts(&self.world, asked);
        // The values in JSON that the texts of the request are made of are sources of the path from here on.
        let mut values = fact::Named::default();
        let held = |name| here.way.source(name).map(|of| of.held.clone());
        let mut made = HashMap::new();
        let headers = parts
            .headers
            .iter()
            .flat_map(|(name, value)| [*name, *value]);
        let texts = [parts.method, parts.address].into_iter().chain(headers);
        for v in texts.chain(parts.body) {
            made.insert(v, units::parts(store, mem, v, &held, &mut values));
        }
        let mut way = here.way.clone();
        values.all.iter().for_each(|value| way.know(value));
        (way, parts, made)
    }

    fn told<'w>(&self, way: &'w Way, parts: Parts, made: &HashMap<Value, Vec<Part>>) -> Told<'w>
    where
        Self: 'w,
    {
        let (store, mem) = (self.store, &self.world.mem);
        let mut named = Named::of(store, way);
        let mut runs = |v: Value| spelled(named.runs(made[&v].clone()));
        let (method, address) = (runs(parts.method), runs(parts.address));
        let has_none = |runs: &Runs| runs.iter().any(|run| run.text.is_none());
        // What a pattern of the page is asked with in the place of one may be none.
        let said = text::whole(store, mem, parts.method).to_string();
        let has_method = !has_none(&method) && is_method(&said) && !is_none(&said);
        let mut is_nameless = !has_method;
        let mut names = Vec::new();
        for (at, (name, _)) in parts.headers.iter().enumerate() {
            if text::has_parts(store, mem, *name) {
                names.push((at, runs(*name)));
            }
            is_nameless |= is_none(&text::whole(store, mem, *name).to_string());
        }
        let headers = parts.headers.into_iter();
        let headers =
            headers.map(|(name, value)| (text::whole(store, mem, name).to_string(), runs(value)));
        let headers: Vec<(String, Runs)> = headers.collect();
        let mut texts: Option<Vec<Option<String>>> = None;
        let body = parts.body.map(|body| {
            let kind = headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("content-type"));
            let kind =
                kind.map(|(_, runs)| runs.iter().filter_map(|run| run.text.as_deref()).collect());
            let kind = kind.unwrap_or_default();
            if text::has_parts(store, mem, body) {
                let own = |part: &Part| part.text.as_ref().map(ToString::to_string);
                texts = Some(made[&body].iter().map(own).collect());
                return Body::Text {
                    kind,
                    runs: runs(body),
                };
            }
            // The units of a body are its bytes.
            let bytes: Vec<u8> = text::units(store, mem, body)
                .iter()
                .map(|unit| *unit as u8)
                .collect();
            let length = bytes.len() as u64;
            let text = match protobuf::form_of(&kind) {
                Some(_) => Some(bytes.iter().map(|byte| char::from(*byte)).collect()),
                None => String::from_utf8(bytes).ok(),
            };
            let from = Vec::new();
            text.map_or(Body::Bytes { length }, |text| Body::Text {
                kind,
                runs: vec![Run {
                    text: Some(text),
                    from,
                }],
            })
        });
        let is_given = |place: &Place| {
            let source = named.names[place.source as usize];
            is_of_code(&store.text(source).to_string())
        };
        let has_path = || nowhere::has_path(&address, &self.examples.bases, is_given);
        let client = way.called().filter(|_| !has_path());
        let client = client.map(|of| of.words(store));
        // One of those that an object nobody gave may have has a letter for a name, which is nobody's either.
        let is_open = |run: &Run| run.text.is_none() || run.from.iter().any(is_given);
        let open_names = names.into_iter();
        let open_names = open_names.filter(|(_, runs)| runs.iter().any(is_open));
        let open_names: Vec<usize> = open_names.map(|(at, _)| at).collect();
        is_nameless |= !open_names.is_empty();
        Told {
            named,
            method,
            address,
            headers,
            body,
            texts,
            is_page: parts.is_page,
            is_nameless,
            has_method,
            client,
            open_names,
        }
    }

    /// The record of the request, by its number and that of its `Ask`. `learns`: what it holds is an example for others from now on.
    fn states(
        &mut self,
        way: &Way,
        told: Told<'_>,
        (next, number): (u32, Option<u32>),
        learns: bool,
    ) -> Record {
        let store = self.store;
        let alike = told.alike();
        let Told {
            mut named,
            method,
            address,
            headers,
            body,
            texts: _,
            is_page,
            is_nameless: _,
            has_method: _,
            client: _,
            open_names: _,
        } = told;
        // The questions that are said name the values that they were asked of.
        let way = &way.with_values();
        named.way = way;
        let (needs, given) = self.chain(&mut named, way);
        let mut record = Record {
            number: next,
            alike,
            example_of: None,
            asked: number,
            is_page,
            sources: named.sources(),
            method,
            address,
            headers,
            body,
            written: Vec::new(),
            holes: Vec::new(),
            at: None,
            needs,
            given: way.given(),
            unexplained: way.given() - given,
            assumed: words(way.assumed).collect(),
            uncalled: way.called().map(|of| of.words(self.store)),
            made_up: way
                .made
                .iter()
                .take(MADE_SAID)
                .map(|of| of.words())
                .collect(),
            heard_of: way
                .heard_of()
                .into_iter()
                .filter(|of| !self.is_own(of))
                .collect(),
        };
        record.leaves_out_attackers();
        for (source, name) in record.sources.iter_mut().zip(&named.names) {
            source.offers = self.offers.get(name).cloned();
        }
        let mut replies = record.sources.iter_mut().filter_map(|of| {
            let (id, _) = replied_to(&of.name)?;
            Some((id, &mut of.reply_to))
        });
        if let Some(first) = replies.next() {
            let mut entries = HashMap::new();
            for given in way.requests.given.iter() {
                entries.entry(given.id()).or_insert(given.entry());
            }
            for (id, reply_to) in std::iter::once(first).chain(replies) {
                let entry = entries.get(&id);
                *reply_to = entry.and_then(|entry| self.recorder.record_of(*entry));
            }
        }
        let is_written = |text: &str| {
            let number = text.parse::<f64>().ok();
            store.is_written(&text.into())
                || number.is_some_and(|number| store.is_written_number(number))
        };
        record.written = record
            .written_values(is_written, |pair| store.is_written_pair(pair))
            .into_iter()
            .collect();
        let values = stands::values_of(way);
        let callers = &self.uncalled.inside.callers;
        let knows = |run: &Run| knows(&named, &values, callers, run);
        let better = (self.examples).says(&mut record, knows, learns);
        self.is_better(better);
        record
    }
}

#[cfg(test)]
mod tests {
    use super::{lacks_value, members};

    #[test]
    fn an_address_without_its_values_is_told_apart() {
        let all = [
            "/a/{}",
            "https://a.test/",
            "https://a.test/a/",
            "/a?b=//c",
            "/a/{},{}",
            "/nullable",
        ];
        assert!(all.iter().all(|address| !lacks_value(address)));
        let none = [
            "https://a.test/a//b",
            "/a/undefined",
            "/a/{},null",
            "/a/%7Bid%7D/b",
            "/[object%20Object]?a=1",
        ];
        assert!(none.iter().all(|address| lacks_value(address)));
    }

    #[test]
    fn the_members_of_json_are_found() {
        let text = r#"{"a" : "b\"c\":", "operationName":"Home","d":[{"e":1}]}
            {"query": {}, "f": "query"}"#;
        let all = [
            "a",
            "operationName",
            "operationName=Home",
            "d",
            "e",
            "query",
            "f",
        ];
        assert_eq!(members(text), all);
        assert_eq!(members(r#""a": "b"#), ["a"]);
    }
}
