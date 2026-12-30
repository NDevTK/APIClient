//! What tells two requests of a document apart: where they go, the names of their fields, the sources of what stands there, and the constants
//! that the page's code has there. What a path puts together, of the time, of chance, of a count or as a signature, is an example of the one
//! request, whatever it looks like, so a text that is no constant is told apart by none of its units.
//!
//! The fields are a set: neither their order nor how many items a list has makes another request, nor that a text stands where a number did.
//!
//! Residual: a text that the code puts together of its constants alone, as `verb + "Items"`, is an example too, and so are the segments of a path
//! told apart each by its units, a time among them. The next diff keeps with a text on the heap that it is of constants alone, and asks that
//! here. Until then an endpoint has one record where a run's requests have two such words, and as many as there are times in its path.

use crate::record::{Body, Field, Kind, Node, Place, Run, Runs, Tag, Value, Wired};
use crate::recorder::OPERATIONS;
use renderer_js::store::Store;
use renderer_page::source::{STATUS, header, replied_to, unnumbered};
use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use url::percent;

/// Any arguments of a function that nothing in the page was seen to call.
const ARGUMENTS: &str = "arguments";

type Sources = BTreeSet<(String, Option<String>)>;

/// What a part of a text is told by.
#[derive(Hash)]
enum Mark {
    Is(String),
    /// Put together on the path.
    Made,
    /// The names of its sources, and the places in those that are JSON.
    Of(Sources),
}

/// A unit of a text that the page has of itself, or all of a run that is from elsewhere, by its place in `Alike::from`.
#[derive(Clone, Copy)]
enum Unit {
    Own(char),
    From(usize),
}

/// How the page's own part of a value is told apart.
#[derive(Clone, Copy, PartialEq)]
enum By {
    Units,
    Constants,
    /// A number is an example always: a count may be any constant by chance.
    Nothing,
}

pub(crate) struct Alike<'s> {
    store: &'s Store,
    /// The names of the record's sources.
    names: Vec<String>,
    /// The sources of a run, and whether its text has a `?`.
    from: Vec<(Sources, bool)>,
    said: BTreeSet<u64>,
}

/// The digest of a field by that of what holds it.
fn within(way: u64, name: impl Hash) -> u64 {
    // Two processes give one text one digest.
    let mut hasher = DefaultHasher::new();
    (way, name).hash(&mut hasher);
    hasher.finish()
}

/// The name of a source, but for what tells which of several it was: a message, a request or a reply of the path by its number, the request that the reply
/// is to by what tells that apart, and the function that nothing called by which of the page's it is.
fn any(store: &Store, name: String) -> String {
    if name.starts_with("arguments of ") {
        return ARGUMENTS.to_owned();
    }
    if let Some(heard) = unnumbered(&name) {
        return heard;
    }
    let Some((_, request)) = replied_to(&name) else {
        return name;
    };
    let (method, address) = request.split_once(' ').unwrap_or((request, ""));
    let address = Run {
        text: Some(address.to_owned()),
        from: Vec::new(),
    };
    let mut of = Alike::new(store, std::iter::empty());
    of.says((method, name.starts_with(STATUS)));
    if let Some((header, _)) = header(&name) {
        of.says(header);
    }
    of.address(&vec![address]);
    format!("reply to {:x}", of.digest())
}

fn text(units: &[Unit]) -> Option<String> {
    let own = |unit: &Unit| match unit {
        Unit::Own(c) => Some(*c),
        Unit::From(_) => None,
    };
    units.iter().map(own).collect()
}

fn is_own(unit: &Unit, c: char) -> bool {
    matches!(unit, Unit::Own(own) if *own == c)
}

/// URL §5.1 application/x-www-form-urlencoded parsing, of a name or a value.
fn decoded(units: &[Unit]) -> Vec<Unit> {
    let mut all = Vec::with_capacity(units.len());
    for run in units.chunk_by(|a, b| matches!((a, b), (Unit::Own(_), Unit::Own(_)))) {
        match text(run) {
            Some(text) => {
                let bytes = percent::decode(text.as_bytes(), true);
                all.extend(String::from_utf8_lossy(&bytes).chars().map(Unit::Own));
            }
            None => all.extend(run),
        }
    }
    all
}

/// The string of JSON that begins behind a quote, without its escapes, and what stands behind it.
fn string(units: &[Unit]) -> (Vec<Unit>, &[Unit]) {
    let (mut all, mut halves) = (Vec::new(), Vec::new());
    let mut rest = units;
    let mut put = |all: &mut Vec<Unit>, half: Option<u16>| match half {
        Some(half) => halves.push(half),
        None => {
            let whole = char::decode_utf16(halves.drain(..));
            all.extend(whole.map(|c| Unit::Own(c.unwrap_or(char::REPLACEMENT_CHARACTER))));
        }
    };
    while let [unit, behind @ ..] = rest {
        rest = behind;
        let (c, behind) = match (unit, rest) {
            (Unit::Own('\\'), [Unit::Own(c), behind @ ..]) => (*c, behind),
            _ => {
                put(&mut all, None);
                if is_own(unit, '"') {
                    return (all, rest);
                }
                all.push(*unit);
                continue;
            }
        };
        rest = behind;
        if c == 'u' {
            let digits = rest.split_at_checked(4);
            let half = digits.and_then(|(digits, _)| u16::from_str_radix(&text(digits)?, 16).ok());
            if half.is_some() {
                put(&mut all, half);
                rest = &rest[4..];
            }
            continue;
        }
        put(&mut all, None);
        all.push(Unit::Own(match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'b' => '\u{8}',
            'f' => '\u{c}',
            c => c,
        }));
    }
    put(&mut all, None);
    (all, rest)
}

fn is_json(units: &[Unit]) -> bool {
    let is_space = |unit: &Unit| matches!(unit, Unit::Own(c) if c.is_ascii_whitespace());
    let first = units.iter().find(|unit| !is_space(unit));
    let last = units.iter().rfind(|unit| !is_space(unit));
    matches!(
        (first, last),
        (Some(Unit::Own('{' | '[')), Some(Unit::Own('}' | ']')))
    )
}

/// The same runs with those of a list that the page joined said twice at the most, as `/{},{}`: how many a reply or an argument has is no fact of
/// the API, and a path is there for each count of them.
pub(crate) fn folded(runs: &Runs) -> Vec<&Run> {
    // Two members of one thing, or the same of two elements of a list.
    let is_beside = |a: &Place, b: &Place| {
        let parts = |of: &Place| -> Vec<String> {
            let path = of.path.iter().flat_map(|path| path.split('/'));
            path.map(str::to_owned).collect()
        };
        let (one, other) = (parts(a), parts(b));
        let last = one.len().saturating_sub(1);
        let is_number = |part: &String| part.parse::<u32>().is_ok();
        let mut pairs = one.iter().zip(&other).enumerate();
        a.source == b.source
            && one.len() == other.len()
            && pairs.all(|(at, (a, b))| a == b || at == last || is_number(a) && is_number(b))
    };
    let is_same = |a: &Run, b: &Run| match a.from.is_empty() && b.from.is_empty() {
        true => a.text == b.text,
        false => {
            a.from.len() == b.from.len() && a.from.iter().zip(&b.from).all(|(a, b)| is_beside(a, b))
        }
    };
    let mut all: Vec<&Run> = Vec::new();
    for run in runs {
        all.push(run);
        // One of the page's own between each two: a value alone, or a key and its value.
        for length in [2, 4] {
            let Some(first) = all.len().checked_sub(2 * length) else {
                break;
            };
            let (one, other) = all[first..].split_at(length);
            let is_list = one.iter().any(|run| !run.from.is_empty())
                && one.iter().any(|run| run.from.is_empty());
            if is_list && one.iter().zip(other).all(|(a, b)| is_same(a, b)) {
                all.truncate(first + length);
            }
        }
    }
    all
}

/// The place of a value in JSON, whichever element of a list it is of, and of a list that was joined whichever member.
fn any_element(path: &str, is_joined: bool) -> String {
    let last = path.matches('/').count();
    let one = |(at, part): (usize, &str)| {
        let is_any = part.parse::<u32>().is_ok() || is_joined && at == last;
        if is_any { "*" } else { part }.to_owned()
    };
    path.split('/')
        .enumerate()
        .map(one)
        .collect::<Vec<_>>()
        .join("/")
}

impl<'s> Alike<'s> {
    pub fn new(store: &'s Store, names: impl Iterator<Item = String>) -> Alike<'s> {
        Alike {
            store,
            names: names.map(|name| any(store, name)).collect(),
            from: Vec::new(),
            said: BTreeSet::new(),
        }
    }

    pub fn digest(&self) -> u64 {
        within(0, &self.said)
    }

    pub fn says(&mut self, what: impl Hash) {
        self.said.insert(within(0, what));
    }

    /// One that is not known is no other for where it is from.
    pub fn method(&mut self, runs: &Runs) {
        let known = runs.iter().map(|run| run.text.as_deref());
        self.says(("method", known.collect::<Option<String>>()));
    }

    /// `name`: none where nobody gave it, as one of those that an object may have.
    pub fn header(&mut self, name: Option<&str>, runs: &Runs) {
        let units = self.units(runs);
        let is_given = runs.iter().any(|run| !run.from.is_empty());
        let name = name.filter(|name| !is_given || name.parse::<u32>().is_err());
        match name {
            Some(name) => self.value(within(0, ("header", name.to_ascii_lowercase())), &units),
            None => {
                let units = self.any_member(&units);
                self.value(within(0, "a header"), &units);
            }
        }
    }

    /// The same with each member that an object nobody gave may have as any of them.
    fn any_member(&mut self, units: &[Unit]) -> Vec<Unit> {
        let any = |path: &Option<String>| {
            let path = path.as_deref()?;
            Some(path.rsplit_once('/').map_or("", |(before, _)| before)).map(|of| format!("{of}/*"))
        };
        let one = |unit: &Unit| match unit {
            Unit::Own(c) => Unit::Own(*c),
            Unit::From(at) => {
                let (from, asks) = &self.from[*at];
                let from = from.iter().map(|(name, path)| (name.clone(), any(path)));
                let from = (from.collect(), *asks);
                self.from.push(from);
                Unit::From(self.from.len() - 1)
            }
        };
        units.iter().map(one).collect()
    }

    /// What tells the name of a member from others, or `None` where it is one of those that an object nobody gave may have. How many a path has of these is
    /// no fact of the API, and neither is how many elements of a list an object has by their numbers.
    ///
    /// `is_given`: its value is from elsewhere.
    fn name(&self, units: &[Unit], is_given: bool) -> Option<Vec<Mark>> {
        let is_element = is_given && text(units).is_some_and(|name| name.parse::<u32>().is_ok());
        let is_open = is_element || units.iter().any(|unit| matches!(unit, Unit::From(_)));
        (!is_open).then(|| self.marks(units, By::Units))
    }

    pub fn address(&mut self, runs: &Runs) {
        let units = self.units(runs);
        let ends = |unit: &Unit| match unit {
            Unit::Own(c) => *c == '?',
            Unit::From(at) => self.from[*at].1,
        };
        // What the page puts with `&` behind an address that it was given is of the query which that has.
        let from = |unit: &Unit| matches!(unit, Unit::From(_));
        let given = units.iter().position(from).unwrap_or(units.len());
        let joined = units[given..].iter().position(|unit| is_own(unit, '&'));
        let (path, query) = match (units.iter().position(ends), joined) {
            (Some(at), _) => units.split_at(at + 1),
            (None, Some(at)) => (&units[..given + at], &units[given + at + 1..]),
            (None, None) => (&units[..], &[][..]),
        };
        let end = query.iter().position(|unit| is_own(unit, '#'));
        let (query, fragment) = query.split_at(end.unwrap_or(query.len()));
        self.marked(within(0, "path"), path, By::Units);
        self.marked(within(0, "fragment"), fragment, By::Units);
        for pair in query.split(|unit| is_own(unit, '&')) {
            let end = pair.iter().position(|unit| is_own(unit, '='));
            let (name, value) = match end {
                Some(end) => (&pair[..end], &pair[end + 1..]),
                None => (pair, &pair[pair.len()..]),
            };
            let is_constant = text(pair).is_some_and(|pair| self.store.is_written_pair(&pair));
            self.entry(&decoded(name), &decoded(value), is_constant);
        }
    }

    pub fn body(&mut self, body: &Body) {
        let kind = match body {
            Body::Text { kind, .. }
            | Body::Json { kind, .. }
            | Body::Form { kind, .. }
            | Body::Wire { kind, .. } => kind.split(';').next().unwrap_or_default(),
            Body::Bytes { .. } => "",
        };
        self.says(("body", kind.trim().to_ascii_lowercase()));
        let way = within(0, "in body");
        match body {
            Body::Bytes { .. } => self.says("bytes"),
            Body::Text { runs, .. } => {
                let units = self.units(runs);
                self.value(way, &units);
            }
            Body::Json { nodes, .. } => self.nodes(way, nodes),
            Body::Form { entries, .. } => {
                for entry in entries {
                    let (name, value) = (self.units(&entry.name), self.units(&entry.value));
                    let pair = text(&name).zip(text(&value));
                    let is_constant = pair.is_some_and(|(name, value)| {
                        self.store.is_written_pair(&format!("{name}={value}"))
                    });
                    self.entry(&name, &value, is_constant);
                    self.says(("file", entry.file.is_some(), &entry.kind));
                }
            }
            Body::Wire { fields, form, .. } => {
                self.says(form);
                self.fields(way, fields);
            }
        }
    }

    fn units(&mut self, runs: &Runs) -> Vec<Unit> {
        let mut all = Vec::new();
        let once = folded(runs);
        // A joined list has its members by their own names where they are those of an object.
        let paths = (runs.iter().flat_map(|run| &run.from)).filter_map(|of| of.path.as_ref());
        let paths: Vec<_> = paths.filter_map(|path| path.rsplit_once('/')).collect();
        let is_beside = |(a, b): (&(&str, &str), &(&str, &str))| a.0 == b.0 && a.1 != b.1;
        let is_list =
            once.len() < runs.len() && paths.iter().zip(paths.iter().skip(1)).any(is_beside);
        for run in once {
            let text = run.text.as_deref();
            if run.from.is_empty()
                && let Some(text) = text
            {
                all.extend(text.chars().map(Unit::Own));
                continue;
            }
            let of = |place: &Place| {
                let path = place.path.as_ref();
                (
                    self.names[place.source as usize].clone(),
                    path.map(|path| any_element(path, is_list)),
                )
            };
            let from = run.from.iter().map(of).collect();
            self.from
                .push((from, text.is_some_and(|text| text.contains('?'))));
            all.push(Unit::From(self.from.len() - 1));
        }
        all
    }

    fn marks(&self, units: &[Unit], by: By) -> Vec<Mark> {
        let mark = |run: &[Unit]| match run {
            [Unit::From(at), ..] => Mark::Of(self.from[*at].0.clone()),
            _ => {
                let own = text(run).expect("they are the page's own");
                let is_told = match by {
                    By::Units => true,
                    By::Constants => self.is_constant(&own),
                    By::Nothing => false,
                };
                if is_told { Mark::Is(own) } else { Mark::Made }
            }
        };
        let runs = units.chunk_by(|a, b| matches!((a, b), (Unit::Own(_), Unit::Own(_))));
        runs.map(mark).collect()
    }

    fn is_constant(&self, text: &str) -> bool {
        if text.contains(|c: char| c.is_ascii_digit()) && text.parse::<f64>().is_ok() {
            return false;
        }
        // What an operator or a conversion of the language makes of a value that is no text.
        let is_word = matches!(text, "" | "true" | "false" | "null" | "undefined");
        is_word || self.store.is_literal(&text.into()) || self.store.is_in_markup(text)
    }

    /// One that is put together with something from elsewhere is told by where that is from: how many pieces the page puts around it is its own affair.
    fn marked(&mut self, way: u64, units: &[Unit], by: By) {
        let mut marks = self.marks(units, by);
        if by != By::Units && marks.len() > 1 {
            let from = marks.into_iter().flat_map(|mark| match mark {
                Mark::Of(from) => from,
                Mark::Is(_) | Mark::Made => BTreeSet::new(),
            });
            marks = vec![Mark::Of(from.collect())];
        }
        self.said.insert(within(way, marks));
    }

    /// `is_constant`: the code has the whole of it, name and value, in one of its texts.
    fn entry(&mut self, name: &[Unit], value: &[Unit], is_constant: bool) {
        let is_given = value.iter().any(|unit| matches!(unit, Unit::From(_)));
        let named = self.name(name, is_given);
        let way = within(within(0, "entry"), &named);
        let any = named.is_none().then(|| self.any_member(value));
        let value = any.as_deref().unwrap_or(value);
        let is_operation = || text(name).is_some_and(|name| OPERATIONS.contains(&&*name));
        match is_constant || is_operation() {
            true => self.marked(way, value, By::Units),
            false => self.value(way, value),
        }
    }

    /// A text that is JSON itself is told by what it says, and so are the strings in that.
    fn value(&mut self, way: u64, units: &[Unit]) {
        let mut left = vec![(way, units.to_vec())];
        while let Some((way, units)) = left.pop() {
            match is_json(&units) {
                true => self.json(way, &units, &mut left),
                false => self.marked(way, &units, By::Constants),
            }
        }
    }

    /// `strings`: takes those that stand in it as values, each with its place.
    fn json(&mut self, way: u64, units: &[Unit], strings: &mut Vec<(u64, Vec<Unit>)>) {
        // Each container that is open, with whether it is a list.
        let mut open: Vec<(u64, bool)> = Vec::new();
        let (mut at, mut is_operation) = (way, false);
        let mut rest = units;
        while let [unit, behind @ ..] = rest {
            rest = behind;
            match unit {
                Unit::Own(c @ ('{' | '[')) => {
                    self.said.insert(within(at, c));
                    open.push((at, *c == '['));
                    at = within(at, "item");
                }
                Unit::Own('}' | ']') => {
                    open.pop();
                }
                Unit::Own(',') => {
                    is_operation = false;
                    at = match open.last() {
                        Some((of, _)) => within(*of, "item"),
                        None => way,
                    };
                }
                Unit::Own('"') => {
                    let (inner, behind) = string(rest);
                    rest = behind;
                    let is_name =
                        open.last().is_some_and(|(_, is_list)| !is_list) && is_named(rest);
                    if is_name {
                        let (of, _) = open[open.len() - 1];
                        is_operation =
                            text(&inner).is_some_and(|name| OPERATIONS.contains(&&*name));
                        at = within(of, self.marks(&inner, By::Units));
                    } else if is_operation {
                        self.marked(at, &inner, By::Units);
                    } else {
                        strings.push((at, inner));
                    }
                }
                Unit::Own(c) if c.is_ascii_whitespace() || *c == ':' => {}
                Unit::Own(_) => {
                    let is_in = |unit: &&Unit| matches!(unit, Unit::Own(c) if c.is_alphanumeric() || "+-._".contains(*c));
                    let length = rest.iter().take_while(is_in).count();
                    let whole = &units[units.len() - rest.len() - 1..][..=length];
                    rest = &rest[length..];
                    let word = text(whole).expect("it is the page's own");
                    let is_word = matches!(&*word, "true" | "false" | "null");
                    let by = if is_word { By::Units } else { By::Nothing };
                    self.marked(at, whole, by);
                }
                Unit::From(_) => self.marked(at, &[*unit], By::Nothing),
            }
        }
    }

    fn nodes(&mut self, way: u64, nodes: &[Node]) {
        let mut open: Vec<u64> = Vec::new();
        for node in nodes {
            open.truncate(node.depth as usize);
            let of = open.last().copied().unwrap_or(way);
            let name = node.name.as_ref().map(|name| self.units(name));
            let is_given = match &node.value {
                Value::Leaf { runs, .. } => runs.iter().any(|run| !run.from.is_empty()),
                Value::Object { .. } | Value::List(_) => false,
            };
            let named = name.as_ref().map(|name| self.name(name, is_given));
            let at = match &named {
                Some(name) => within(of, name),
                None => within(of, "item"),
            };
            open.push(at);
            match &node.value {
                Value::Object { is_open, .. } => {
                    self.said.insert(within(at, ('{', is_open)));
                }
                Value::List(_) => {
                    self.said.insert(within(at, '['));
                }
                Value::Leaf { kind, runs } => {
                    let name = name.as_deref().and_then(text);
                    let is_operation = name.is_some_and(|name| OPERATIONS.contains(&&*name));
                    let is_any = matches!(named, Some(None));
                    self.leaf(at, *kind, (runs, is_any), is_operation);
                }
            }
        }
    }

    /// `is_any`: it is one of the members that an object nobody gave may have.
    fn leaf(
        &mut self,
        at: u64,
        kind: Option<Kind>,
        (runs, is_any): (&Runs, bool),
        is_operation: bool,
    ) {
        let mut units = self.units(runs);
        if is_any {
            units = self.any_member(&units);
        }
        match kind {
            _ if is_operation => self.marked(at, &units, By::Units),
            Some(Kind::Truth | Kind::Null) => self.marked(at, &units, By::Units),
            Some(Kind::Number) => self.marked(at, &units, By::Nothing),
            Some(Kind::Text | Kind::Json) | None => self.value(at, &units),
        }
    }

    fn fields(&mut self, way: u64, fields: &[Field]) {
        let mut open: Vec<u64> = Vec::new();
        for field in fields {
            open.truncate(field.depth as usize);
            let of = open.last().copied().unwrap_or(way);
            let at = match &field.tag {
                Tag::Whole | Tag::Frame { .. } => of,
                Tag::Field { number, .. } => within(of, number),
            };
            open.push(at);
            match &field.value {
                Wired::Message(_) | Wired::Frames(_) => {
                    self.said.insert(within(at, "message"));
                }
                Wired::Leaf { kind, runs } => {
                    self.leaf(at, Some(*kind), (runs, false), false);
                }
                Wired::Bytes(runs) => {
                    let units = self.units(runs);
                    self.marked(at, &units, By::Nothing);
                }
            }
        }
    }
}

/// Whether the string before it is the name of a member.
fn is_named(behind: &[Unit]) -> bool {
    let is_space = |unit: &&Unit| matches!(unit, Unit::Own(c) if c.is_ascii_whitespace());
    behind
        .iter()
        .find(|unit| !is_space(unit))
        .is_some_and(|unit| is_own(unit, ':'))
}
