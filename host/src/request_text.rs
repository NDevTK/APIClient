//! A recorded request written out as one a person can send: its address, its headers and its body in the body's own
//! format, and the same as a curl command, a fetch() call and an HTTP message. A value the run did not determine stands as
//! its example, or, with none, as what the renderer has stand for it, which is marked where nobody has that value, or as a placeholder `<name>` that
//! says it has to be filled in. The values are the page's and its servers' bytes, so every format quotes them.

use apiclient_net_stack::base::base64::base64_encode;
use apiclient_net_stack::base::json::json_writer::quoted;
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use apiclient_view::body::{ByteSpan, Composed, Encoding, Leaf, LeafKind, Node, NodeValue, Wire};
use apiclient_view::endpoint::ObservedRequest;
use apiclient_view::surface::{ApiRow, Body, BodyContent, Domain, Header, Location, Param};
use apiclient_view::unknown::{Span, Stands, Unknown, Why};
use apiclient_zone::json_fields::{is_unset, laid};

use crate::person_send::Adds;
use crate::{plain_words, wire_body};

/// What a value of the request is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    /// The page's own act on this visit sent or named it, here or, of a record that knows no value, to the same address.
    Seen,
    /// The page's code computed it.
    Computed,
    /// An example of a value the code takes from elsewhere.
    Example,
    /// Something of its kind, for a value that nothing has said yet.
    Made,
    /// Nothing, as by the page where it has none.
    LeftOut,
    /// Nothing the run saw says what it is.
    Unknown,
}

impl Mark {
    /// What a text is of which one part is this and another that: the less known of the two.
    fn and(self, other: Mark) -> Mark {
        let order = [Mark::Unknown, Mark::Made, Mark::Example];
        let is_one = |mark: &&Mark| self == **mark || other == **mark;
        order.iter().find(is_one).copied().unwrap_or(self)
    }

    pub fn word(self) -> &'static str {
        match self {
            Mark::Seen => "seen",
            Mark::Computed => "computed",
            Mark::Example => "example",
            Mark::Made => "made up",
            Mark::LeftOut => "left out",
            Mark::Unknown => "fill in",
        }
    }
}

/// A value that comes from elsewhere: what it is called in the request, its type and source, the example that stands for
/// it, what the page's checks ask of it, and what else was sent in its place.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Input {
    pub name: String,
    pub kind: Option<LeafKind>,
    pub from: String,
    pub attacker: bool,
    pub example: Option<String>,
    pub domain: Domain,
}

/// One line of the body as the panel shows it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Line {
    pub mark: Option<Mark>,
    pub text: String,
}

/// A member of the body as the panel shows it, a container before what it holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Member {
    /// Its node in the body, if it is one.
    pub at: Option<usize>,
    /// How many containers of the body hold it.
    pub depth: usize,
    /// Its name, or its place in a list from 0 on.
    pub name: String,
    pub kind: &'static str,
    pub value: String,
    /// None for a container.
    pub mark: Option<Mark>,
    /// What the page's code reads it from, and why the value stands there, or nothing for one that is written in the code.
    pub from: String,
    pub is_attackers: bool,
}

/// What a kind of value is called.
pub fn kind_word(leaf: &Leaf) -> &'static str {
    let of = |kind| match kind {
        LeafKind::String => "text",
        LeafKind::Number => "number",
        LeafKind::Boolean => "true or false",
        LeafKind::Null => "null",
        LeafKind::File => "file",
        LeafKind::Json => "JSON",
        LeafKind::Unknown => "",
    };
    match (leaf.kind, leaf.example_kind) {
        (LeafKind::Unknown, Some(kind)) => of(kind),
        (kind, _) => of(kind),
    }
}

/// Where the part of the query begins that the page's own bytes began last, with its sign, in the address and in its template, or none where that
/// is a part of the path or the fragment.
type Begins = Option<(usize, usize)>;

/// What a text is that stands for a value that is not known.
fn mark_of(of: &Stands) -> Mark {
    match is_made(of) {
        true => Mark::Made,
        false => Mark::Example,
    }
}

/// The text that a path makes for one that nothing is asked of. Shown to a person it would read as a value.
pub const MADE_TEXT: &str = "text";

/// Whether nobody has the text: it has the look of what is to stand there.
pub fn is_made(of: &Stands) -> bool {
    matches!(of.why, Why::Made | Why::Server(_))
}

/// What a stretch of bytes is, and what stands in it: the text or the numbers that it may be, or the first of its bytes.
fn bytes_read(n: &Node, spans: &[ByteSpan]) -> (&'static str, String) {
    const SHOWN: usize = 24;
    if let Some(text) = &n.may_be_text {
        return ("bytes that read as text", text.clone());
    }
    if !n.packed.is_empty() {
        return ("bytes that read as numbers", n.packed.join(", "));
    }
    let length: u64 = spans.iter().map(|of| of.length).sum();
    let Some(all) = wire_body::bytes_of(spans).filter(|all| !all.is_empty()) else {
        return ("bytes", format!("{length} of them"));
    };
    let first: Vec<String> = all
        .iter()
        .take(SHOWN)
        .map(|of| format!("{of:02x}"))
        .collect();
    let more = match all.len() > SHOWN {
        true => format!(" \u{2026}, {length} of them"),
        false => String::new(),
    };
    ("bytes", format!("{}{more}", first.join(" ")))
}

/// Whether nothing but that it is an object is known of what stands there.
pub fn is_open(leaf: &Leaf) -> bool {
    let of = leaf.spans.iter().filter_map(|of| of.stands.as_ref());
    leaf.example_kind == Some(LeafKind::Json) && of.map(|of| &of.text[..]).eq(["{}"])
}

/// Behind the last member of each container that ends where a node stands that so many hold: whether it has members that are not known.
fn leaves(around: &mut Vec<(String, usize, bool)>, depth: usize, to: &mut Vec<Member>) {
    while around.len() > depth {
        let (.., has_more) = around.pop().expect("one is left");
        to.extend(has_more.then(|| Member {
            at: None,
            depth: around.len(),
            name: String::new(),
            kind: "",
            value: plain_words::MORE.to_owned(),
            mark: Some(Mark::Unknown),
            from: String::new(),
            is_attackers: false,
        }));
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Payload {
    Text(String),
    /// Bytes that are no text.
    Bytes(Vec<u8>),
}

/// What a value is called after `name`, which the page chose as long as it liked and which stands once for each value.
fn short(name: &str) -> &str {
    const LONGEST: usize = 80;
    name.char_indices()
        .nth(LONGEST)
        .map_or(name, |(end, _)| &name[..end])
}

/// The names of the inputs, each another.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Names {
    /// Of each name that was wanted, the one that each unknown has by it, and how many were tried.
    wanted: HashMap<String, (HashMap<Unknown, String>, usize)>,
    taken: HashSet<String>,
}

impl Names {
    /// The name of the unknown where it is to be `wanted`, and whether it is a new one.
    fn of(&mut self, wanted: &str, unknown: &Unknown) -> (String, bool) {
        let wanted = short(wanted);
        let (had, count) = self.wanted.entry(wanted.to_owned()).or_default();
        if let Some(name) = had.get(unknown) {
            return (name.clone(), false);
        }
        loop {
            *count += 1;
            let name = match *count {
                1 => wanted.to_owned(),
                k => format!("{wanted}-{k}"),
            };
            if self.taken.insert(name.clone()) {
                had.insert(unknown.clone(), name.clone());
                return (name, true);
            }
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RequestText {
    pub method: String,
    pub address: String,
    /// The address as a list labels it, every part the page does not fix by a name, an example or not.
    pub template: String,
    /// The mark of each address part a param is, with its name.
    pub address_values: Vec<(String, String, Mark)>,
    /// Each header with its value and the value's mark.
    pub headers: Vec<(String, String, Mark)>,
    pub body: Option<Payload>,
    pub body_lines: Vec<Line>,
    /// The members of a body that has some, and else nothing.
    pub members: Vec<Member>,
    /// Whether the body is a message that is written as a list.
    pub is_message: bool,
    pub inputs: Vec<Input>,
    /// What the browser has beside that, where a document is known that it is of.
    pub adds: Option<Adds>,
    known: Mark,
    origin: String,
    names: Names,
}

/// `s` as it stands between a JSON string's quotes.
fn json_inner(s: &str) -> String {
    let q = quoted(s);
    q[1..q.len() - 1].to_owned()
}

/// `s` as application/x-www-form-urlencoded writes a name or a value.
fn form_encoded(s: &str) -> String {
    url::form::encoded(s)
}

fn as_it_is(s: &str) -> String {
    s.to_owned()
}

/// The identifier of one of those that `many` is the plural of. A guess about the page, so a label and never a request's text.
pub fn one_of(many: &str) -> Option<String> {
    let one = if let Some(stem) = many.strip_suffix("ies") {
        format!("{stem}y")
    } else if ["sses", "xes", "ches", "shes"]
        .iter()
        .any(|e| many.ends_with(e))
    {
        many.strip_suffix("es")?.to_owned()
    } else if ["ss", "us", "is"].iter().any(|e| many.ends_with(e)) {
        return None;
    } else {
        many.strip_suffix('s')?.to_owned()
    };
    let is_word = one.len() > 1 && one.chars().all(|c| c.is_alphabetic() || "-_".contains(c));
    is_word.then(|| format!("{one} id"))
}

/// What a reader calls the part of a path that the endpoint's template has this name for.
pub fn part_name(name: &str) -> String {
    let id = name.strip_suffix(" id").and_then(one_of);
    let value = || {
        let before = name.strip_suffix(" value")?;
        Some(one_of(before).unwrap_or_else(|| "value".to_owned()))
    };
    id.or_else(value).unwrap_or_else(|| name.to_owned())
}

/// What a reader calls a part of an address that the page's code names nothing, behind `before`: the parameter whose value it is, one of
/// those that the segment before it is a plural of, or in a word where it comes from.
fn unnamed(before: &str, unknown: &Unknown) -> String {
    let path = match before.split_once("://") {
        Some((_, rest)) => rest.split_once('/').map_or("", |(_, path)| path),
        None => before,
    };
    let parameter = path.strip_suffix('=');
    let parameter = parameter.and_then(|path| path.rsplit(['?', '&']).next());
    if let Some(name) = parameter.filter(|name| !name.is_empty()) {
        return plain_words::decoded(name);
    }
    let many = path.strip_suffix('/');
    let many = many.and_then(|path| path.rsplit('/').next());
    let one = many.and_then(|many| one_of(short(many)));
    one.unwrap_or_else(|| unknown.word().unwrap_or("value").to_owned())
}

/// Whether `sent` can be what `spans` spell: it begins and ends with the page's own bytes there.
pub fn fits(spans: &[Span], sent: &str) -> bool {
    let known = |s: Option<&Span>| -> String {
        let own = s.filter(|s| s.unknown.is_none());
        own.and_then(|s| s.text.clone()).unwrap_or_default()
    };
    let (first, last) = (known(spans.first()), known(spans.last()));
    sent.len() >= first.len() + last.len() && sent.starts_with(&first) && sent.ends_with(&last)
}

impl RequestText {
    /// The name of the input that is `from`, `wanted` unless another input has it: noted among the inputs where it is a new one.
    fn input(
        &mut self,
        wanted: &str,
        unknown: &Unknown,
        make: impl FnOnce(String, String) -> Input,
    ) -> String {
        let (name, is_new) = self.names.of(wanted, unknown);
        if is_new {
            let from = plain_words::unknown(unknown, &self.origin);
            self.inputs.push(make(name.clone(), from));
        }
        name
    }

    /// `spans` as text, each part through `write`, an unknown with no example as its placeholder; and what the whole is.
    fn spans(
        &mut self,
        spans: &[Span],
        wanted: &str,
        leaf: Option<&Leaf>,
        write: fn(&str) -> String,
    ) -> (String, Mark) {
        let mut out = String::new();
        let mut mark = self.known;
        for s in spans {
            let Some(u) = &s.unknown else {
                out.push_str(&write(
                    s.text.as_deref().expect("a known span states its text"),
                ));
                continue;
            };
            let name = self.input(wanted, u, |name, from| Input {
                name,
                kind: leaf.map(|l| l.kind),
                from,
                attacker: u.is_attackers(),
                example: s.text.clone(),
                domain: leaf.map(|l| l.domain.clone()).unwrap_or_default(),
            });
            mark = mark.and(match (&s.text, &s.stands) {
                (Some(_), _) => Mark::Example,
                (None, Some(of)) => mark_of(of),
                (None, None) => Mark::Unknown,
            });
            match s.value() {
                Some(value) => out.push_str(&write(value)),
                None => {
                    let _ = write!(out, "<{name}>");
                }
            }
        }
        (out, mark)
    }

    /// A leaf as JSON writes it: a text in quotes, and so is one whose type nothing says.
    fn json_leaf(&mut self, leaf: &Leaf, wanted: &str) -> (String, Mark) {
        let kind = match leaf.kind {
            LeafKind::Unknown => leaf.example_kind.unwrap_or(LeafKind::Unknown),
            k => k,
        };
        let is_text = matches!(kind, LeafKind::String | LeafKind::File | LeafKind::Unknown);
        if is_text || leaf.spans.iter().any(|of| of.value().is_none()) {
            let (s, mark) = self.spans(&leaf.spans, wanted, Some(leaf), json_inner);
            (format!("\"{s}\""), mark)
        } else {
            self.spans(&leaf.spans, wanted, Some(leaf), as_it_is)
        }
    }

    /// A node's name, and what a placeholder of its value is called: an item is called after the member that holds it.
    fn name_of(&mut self, n: &Node, holder: &str) -> (Option<String>, String) {
        match &n.name {
            None => (None, holder.to_owned()),
            Some(m) if m.spans.is_empty() => (Some(m.text.clone()), short(&m.text).to_owned()),
            Some(m) => {
                let (s, _) = self.spans(&m.spans, "name", None, as_it_is);
                let called = short(s.trim_matches(['<', '>'])).to_owned();
                (Some(s), called)
            }
        }
    }

    /// Its members, each with its value as a person reads it, or the body itself where nothing but that it is an object is known.
    fn members(&mut self, b: &Composed) -> Vec<Member> {
        let mut all = Vec::new();
        let body = &b.nodes[0];
        let is_known = match &body.value {
            NodeValue::Object(0) => !body.is_open,
            NodeValue::Leaf(leaf) => !is_open(leaf),
            _ => true,
        };
        // The containers around a node, each with its name, how many of its nodes were there, and whether it has others.
        let mut around = vec![("value".to_owned(), 0, is_known && body.is_open)];
        for (node, n) in b.nodes.iter().enumerate().skip(usize::from(is_known)) {
            leaves(&mut around, n.depth.max(1), &mut all);
            let (holder, count, _) = around.last_mut().expect("the body holds each");
            let (holder, at) = (holder.clone(), std::mem::replace(count, *count + 1));
            let (name, wanted) = self.name_of(n, &holder);
            if is_unset(n) || matches!(n.wire, Some(Wire::Within)) {
                around.push((holder, 0, false));
                continue;
            }
            let name = match n.wire {
                Some(_) => wire_body::label(n),
                None => name,
            };
            let mut one = Member {
                at: Some(node),
                depth: n.depth.saturating_sub(1),
                name: name.unwrap_or_else(|| match n.depth {
                    0 => "body".to_owned(),
                    _ => at.to_string(),
                }),
                kind: "",
                value: String::new(),
                mark: None,
                from: String::new(),
                is_attackers: false,
            };
            let count = |count: usize| match count {
                0 => "empty".to_owned(),
                _ => String::new(),
            };
            match &n.value {
                NodeValue::Object(0) if n.is_open => {
                    (one.kind, one.value) = ("object", plain_words::OPEN.to_owned());
                    one.mark = Some(Mark::Unknown);
                }
                NodeValue::Object(k)
                | NodeValue::Fields(k)
                | NodeValue::Message(k)
                | NodeValue::Frames(k) => (one.kind, one.value) = ("object", count(*k)),
                NodeValue::Quoted => one.kind = "text of JSON",
                NodeValue::Array(k) => (one.kind, one.value) = ("list", count(*k)),
                NodeValue::Bytes(spans) => {
                    (one.kind, one.value) = bytes_read(n, spans);
                    let unknowns = || spans.iter().filter_map(|of| of.unknown.as_ref());
                    let is_whole = spans.iter().all(|of| of.bytes.is_some());
                    one.mark = Some(match (is_whole, unknowns().next()) {
                        (false, _) => Mark::Unknown,
                        (true, Some(_)) => Mark::Example,
                        (true, None) => self.known,
                    });
                    if unknowns().next().is_some() {
                        one.from = plain_words::unknown(&Unknown::of(unknowns()), &self.origin);
                        one.is_attackers = unknowns().any(Unknown::is_attackers);
                    }
                }
                NodeValue::Leaf(leaf) => {
                    let (value, mark) = self.spans(&leaf.spans, &wanted, Some(leaf), as_it_is);
                    (one.kind, one.value, one.mark) = (kind_word(leaf), value, Some(mark));
                    if let Some(file) = &n.filename {
                        one.value.clone_from(file);
                    }
                    if is_open(leaf) {
                        (one.kind, one.value) = ("object", plain_words::OPEN.to_owned());
                        one.mark = Some(Mark::Unknown);
                    }
                    let unknowns = || leaf.spans.iter().filter_map(|of| of.unknown.as_ref());
                    if unknowns().next().is_some() {
                        let from = plain_words::unknown(&Unknown::of(unknowns()), &self.origin);
                        one.from = plain_words::from_and_why(from, &leaf.spans);
                        one.is_attackers = unknowns().any(Unknown::is_attackers);
                    }
                }
            }
            let has_more = n.is_open && !matches!(n.value, NodeValue::Object(0));
            around.push((wanted, 0, has_more));
            all.push(one);
        }
        leaves(&mut around, 0, &mut all);
        all
    }

    /// `b` as JSON for a reader, a value a line and two spaces a level, and as the page's code wrote it, which a server may have a signature
    /// of.
    ///
    /// Residual. Not covered: a text that `JSON.stringify()` would write otherwise, as one with spaces. The next diff builds: the page's own
    /// text between the values in the record. Absence shows as: a signed request with such a body that the server refuses.
    fn json(&mut self, b: &Composed) -> (Vec<Line>, String) {
        struct Open {
            left: usize,
            close: char,
            name: String,
            /// Where the text begins that the JSON in it is written as.
            quoted: Option<usize>,
        }
        let mut open: Vec<Open> = Vec::new();
        let (mut lines, mut whole) = (Vec::new(), String::new());
        for n in &b.nodes {
            let comma = open.last_mut().is_some_and(|o| {
                o.left -= 1;
                o.left > 0
            });
            let holder = open.last().map_or("value", |o| o.name.as_str()).to_owned();
            let (name, wanted) = self.name_of(n, &holder);
            let mut text = "  ".repeat(n.depth);
            if let Some(name) = &name {
                let _ = write!(text, "{}: ", quoted(name));
                let _ = write!(whole, "{}:", quoted(name));
            }
            let mut mark = None;
            let container = match &n.value {
                NodeValue::Quoted => Some((1, '"', '"')),
                NodeValue::Object(k) | NodeValue::Fields(k) => Some((*k, '{', '}')),
                NodeValue::Array(k) => Some((*k, '[', ']')),
                // JSON holds none of these, and their encodings are written elsewhere.
                NodeValue::Bytes(_) | NodeValue::Message(_) | NodeValue::Frames(_) => None,
                NodeValue::Leaf(leaf) => {
                    let (s, m) = self.json_leaf(leaf, &wanted);
                    text.push_str(&s);
                    whole.push_str(&s);
                    mark = Some(m);
                    None
                }
            };
            if let Some((k, start, end)) = container {
                text.push(start);
                whole.push(start);
                if k == 0 {
                    text.push(end);
                    whole.push(end);
                } else {
                    open.push(Open {
                        left: k,
                        close: end,
                        name: wanted,
                        quoted: matches!(n.value, NodeValue::Quoted).then_some(whole.len()),
                    });
                    lines.push(Line { mark, text });
                    continue;
                }
            }
            if comma {
                text.push(',');
                whole.push(',');
            }
            lines.push(Line { mark, text });
            while open.last().is_some_and(|o| o.left == 0) {
                let o = open.pop().expect("one is open");
                let mut text = "  ".repeat(open.len());
                if let Some(begin) = o.quoted {
                    let own = whole.split_off(begin);
                    whole.push_str(&json_inner(&own));
                }
                text.push(o.close);
                whole.push(o.close);
                if open.last().is_some_and(|p| p.left > 0) {
                    text.push(',');
                    whole.push(',');
                }
                lines.push(Line { mark: None, text });
            }
        }
        (lines, whole)
    }

    /// The entries of a form, each with its name and value through `write`, and its node.
    fn entries<'b>(
        &mut self,
        b: &'b Composed,
        write: fn(&str) -> String,
    ) -> Vec<(String, String, Mark, &'b Node)> {
        let mut v = Vec::new();
        for n in &b.nodes[1..] {
            let (name, wanted) = self.name_of(n, "value");
            let NodeValue::Leaf(leaf) = &n.value else {
                continue;
            };
            let (text, mark) = if leaf.kind == LeafKind::File {
                (format!("<{wanted}>"), Mark::Unknown)
            } else {
                self.spans(&leaf.spans, &wanted, Some(leaf), write)
            };
            v.push((name.unwrap_or_default(), text, mark, n));
        }
        v
    }

    /// The entries as HTML §4.10.22.6 Converting an entry list to a list of name-value pairs has them: a file's value is
    /// its name.
    fn pairs<'b>(
        &mut self,
        b: &'b Composed,
        write: fn(&str) -> String,
    ) -> Vec<(String, String, Mark, &'b Node)> {
        let mut entries = self.entries(b, write);
        for (_, value, mark, n) in &mut entries {
            if let (NodeValue::Leaf(leaf), Some(f)) = (&n.value, &n.filename)
                && leaf.kind == LeafKind::File
            {
                (*value, *mark) = (write(f), self.known);
            }
        }
        entries
    }

    fn multipart(&mut self, b: &Composed, mime: Option<&str>) -> String {
        let boundary = mime
            .and_then(|m| m.split_once("boundary="))
            .map_or("boundary", |(_, b)| b)
            .to_owned();
        let mut out = String::new();
        for (name, value, _, n) in self.entries(b, as_it_is) {
            // HTML §4.10.22.8 Multipart form data escapes these three in a name and a filename.
            let field = |s: &str| {
                s.replace('\n', "%0A")
                    .replace('\r', "%0D")
                    .replace('"', "%22")
            };
            let _ = write!(
                out,
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"",
                field(&name)
            );
            if let Some(f) = &n.filename {
                let _ = write!(out, "; filename=\"{}\"", field(f));
            }
            if let Some(t) = &n.content_type {
                let _ = write!(out, "\r\nContent-Type: {t}");
            }
            let _ = write!(out, "\r\n\r\n{value}\r\n");
        }
        let _ = write!(out, "--{boundary}--\r\n");
        out
    }

    /// The bytes of a buffer, whose unknown ranges no text can stand in for: known where every range is.
    fn bytes(&mut self, spans: &[ByteSpan]) -> Payload {
        let mut all = Some(Vec::new());
        let mut at = 0u64;
        for s in spans {
            let bytes = s.bytes.as_deref();
            let end = at.saturating_add(s.length);
            let range = format!("bytes-{at}-{}", end.saturating_sub(1));
            let mark = match (&s.unknown, &bytes) {
                (None, _) => self.known,
                (Some(_), Some(_)) => Mark::Example,
                (Some(_), None) => Mark::Unknown,
            };
            let hex = bytes.as_ref().map_or(format!("<{range}>"), |b| {
                b.iter().map(|x| format!("{x:02x} ")).collect::<String>()
            });
            self.body_lines.push(Line {
                mark: Some(mark),
                text: hex.trim_end().to_owned(),
            });
            if let Some(u) = &s.unknown {
                self.input(&range, u, |name, from| Input {
                    name,
                    kind: None,
                    from,
                    attacker: u.is_attackers(),
                    example: s.bytes.is_some().then(|| hex.trim_end().to_owned()),
                    domain: s.domain.clone(),
                });
            }
            match (&mut all, bytes) {
                (Some(v), Some(b)) => v.extend(b),
                _ => all = None,
            }
            at = end;
        }
        match all {
            Some(v) => Payload::Bytes(v),
            None => Payload::Text(
                self.body_lines
                    .iter()
                    .map(|l| l.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
        }
    }

    /// A message's records, one a line and two spaces a level, each by its field's number.
    fn wire(&mut self, b: &Composed) -> Vec<Line> {
        let mut lines = Vec::new();
        for n in &b.nodes[1..] {
            let label = wire_body::label(n).unwrap_or_else(|| "message".to_owned());
            let wanted = match (&n.member, n.wire) {
                (Some(m), _) => m.clone(),
                (None, Some(Wire::Field { number, .. })) => format!("field-{number}"),
                _ => "message".to_owned(),
            };
            let (value, mark) = match &n.value {
                NodeValue::Leaf(leaf) => {
                    let (s, m) = self.json_leaf(leaf, &wanted);
                    (s, Some(m))
                }
                NodeValue::Bytes(spans) => {
                    let known = wire_body::bytes_of(spans);
                    let mark = match (&known, spans.iter().any(|s| s.unknown.is_some())) {
                        (None, _) => Mark::Unknown,
                        (Some(_), true) => Mark::Example,
                        (Some(_), false) => self.known,
                    };
                    let hex =
                        |v: Vec<u8>| v.iter().map(|x| format!(" {x:02x}")).collect::<String>();
                    let mut s = known.map_or(format!(" <{wanted}>"), hex);
                    if let Some(t) = &n.may_be_text {
                        let _ = write!(s, " (as text: {})", quoted(t));
                    }
                    if !n.packed.is_empty() {
                        let _ = write!(s, " (as a list of numbers: {})", n.packed.join(", "));
                    }
                    (format!("bytes{s}"), Some(mark))
                }
                _ => (String::new(), None),
            };
            lines.push(Line {
                mark,
                text: format!("{}{label}: {value}", "  ".repeat(n.depth - 1))
                    .trim_end()
                    .to_owned(),
            });
        }
        lines
    }

    fn compose_body(&mut self, b: &Composed, mime: Option<&str>) {
        self.members = self.members(b);
        self.is_message = laid(&b.nodes).contains(&Vec::new());
        let table = |entries: &[(String, String, Mark, &Node)]| -> Vec<Line> {
            entries
                .iter()
                .map(|(name, value, mark, n)| Line {
                    mark: Some(*mark),
                    text: match &n.filename {
                        Some(f) => format!("{name} = file {f}"),
                        None => format!("{name} = {value}"),
                    },
                })
                .collect()
        };
        let text = match (b.encoding, &b.nodes[0].value) {
            (_, NodeValue::Bytes(spans)) => {
                self.body = Some(self.bytes(spans));
                return;
            }
            (Encoding::Protobuf | Encoding::Grpc | Encoding::GrpcText, _) => {
                self.body_lines = self.wire(b);
                self.body = Some(match (wire_body::encode(b), b.encoding) {
                    (Some(v), Encoding::GrpcText) => Payload::Text(base64_encode(&v)),
                    (Some(v), _) => Payload::Bytes(v),
                    (None, _) => {
                        let lines = self.body_lines.iter().map(|l| l.text.as_str());
                        Payload::Text(lines.collect::<Vec<_>>().join("\n"))
                    }
                });
                return;
            }
            (Encoding::Json, _) => {
                let (lines, whole) = self.json(b);
                self.body_lines = lines;
                whole
            }
            (Encoding::Text, NodeValue::Fields(_)) => {
                let entries = self.pairs(b, as_it_is);
                self.body_lines = table(&entries);
                // HTML §4.10.22.9 Plain text form data.
                let line = |(name, value, _, _): &(String, String, Mark, &Node)| {
                    format!("{name}={value}\r\n")
                };
                entries.iter().map(line).collect()
            }
            (Encoding::Form, NodeValue::Fields(_)) => {
                self.body_lines = table(&self.pairs(b, as_it_is));
                self.pairs(b, form_encoded)
                    .iter()
                    .map(|(name, value, _, _)| format!("{}={value}", form_encoded(name)))
                    .collect::<Vec<_>>()
                    .join("&")
            }
            (Encoding::Multipart, NodeValue::Fields(_)) => {
                self.body_lines = table(&self.entries(b, as_it_is));
                self.multipart(b, mime)
            }
            (_, NodeValue::Leaf(leaf)) => {
                let (text, mark) = self.spans(&leaf.spans, "body", Some(leaf), as_it_is);
                self.body_lines = text
                    .split('\n')
                    .map(|l| Line {
                        mark: Some(mark),
                        text: l.to_owned(),
                    })
                    .collect();
                text
            }
            // An encoding and a structure the engine never pairs state no text.
            _ => return,
        };
        self.body = Some(Payload::Text(text));
    }

    /// The value a param of the query stands as.
    fn param(&mut self, p: &Param) -> (String, Mark) {
        let example = &p.examples.first().expect("a param has its value").text;
        let Some(unknown) = &p.unknown else {
            return (example.clone(), self.known);
        };
        let (example, mark) = match &p.stands {
            None => (example, Mark::Example),
            Some(of) => (&of.text, mark_of(of)),
        };
        let read = plain_words::decoded;
        self.input(&read(&p.name), unknown, |name, from| Input {
            name,
            kind: None,
            from,
            attacker: unknown.is_attackers(),
            example: Some(read(example)),
            domain: p.domain.clone(),
        });
        (example.clone(), mark)
    }

    /// The method: where the page's code takes it from elsewhere the one that the page itself sends here by, else its example or a
    /// placeholder.
    fn compose_method(&mut self, a: &ApiRow) {
        let Some(unknown) = &a.method.unknown else {
            self.method = a.method.spelled();
            return;
        };
        let known = a.sent_here.method.clone().or_else(|| a.method.text.clone());
        let name = self.input("method", unknown, |name, from| Input {
            name,
            kind: None,
            from,
            attacker: unknown.is_attackers(),
            example: known.clone(),
            domain: Domain::default(),
        });
        self.method = known.unwrap_or_else(|| format!("<{name}>"));
    }

    /// The header `h` of `a`. One whose unknown has no value stands as the page itself sent it here, where it did.
    fn compose_header(&mut self, a: &ApiRow, h: &Header) {
        let own = |(n, _): &&(String, String)| n.eq_ignore_ascii_case(&h.name);
        let sent = a.sent_here.headers.iter().find(own);
        let sent = sent.map(|(_, v)| v).filter(|v| fits(&h.value, v));
        let (value, mut mark) = self.spans(&h.value, &h.name, None, as_it_is);
        if mark == Mark::Unknown {
            for i in self.inputs.iter_mut().filter(|i| i.name == short(&h.name)) {
                i.example = sent.cloned();
            }
        }
        let value = match sent {
            Some(v) if mark == Mark::Unknown => {
                mark = Mark::Seen;
                v.clone()
            }
            _ => value,
        };
        self.headers.push((h.name.clone(), value, mark));
    }

    fn compose_address(&mut self, a: &ApiRow) {
        let (mut out, mut template) = (String::new(), String::new());
        // Where the label begins of the unknown that the next part touches, and whether something names it: those that touch are one there.
        let mut label_at: Option<(usize, bool)> = None;
        // What was before the parameter that was left out last.
        let mut cut: Option<char> = None;
        let mut begins: Begins = None;
        for (k, s) in a.address.iter().enumerate() {
            if s.unknown.is_none() {
                let own = s.text.as_deref().expect("the page's own part has a text");
                let sign = cut.take().filter(|_| own.starts_with('&'));
                let own = match sign {
                    Some(sign) => format!("{sign}{}", &own[1..]),
                    None => own.to_owned(),
                };
                if let Some(at) = own.rfind(['?', '&', '/', '#']) {
                    let is_one = own[at..].starts_with(['?', '&']);
                    begins = is_one.then_some((out.len() + at, template.len() + at));
                }
                out.push_str(&own);
                template.push_str(&own);
                label_at = label_at.filter(|_| own.is_empty());
                continue;
            }
            let is_named = s.name().is_some();
            let label = match (s.name(), &s.unknown) {
                (None, Some(unknown)) => unnamed(&template, unknown),
                (name, _) => name.unwrap_or_default().to_owned(),
            };
            let wanted = match is_named {
                true => label.clone(),
                false => label.replace(' ', "-"),
            };
            let next = a.address.get(k + 1).and_then(|next| next.text.as_deref());
            let is_whole = next.is_none_or(|next| next.starts_with(['&', '#']));
            let is_value = out.ends_with('=') && template.ends_with('=');
            let is_left_out = s.is_optional && s.text.is_none() && is_whole && is_value;
            if let Some((at, in_template)) = begins.take_if(|_| is_left_out) {
                cut = out[at..].chars().next();
                out.truncate(at);
                template.truncate(in_template);
                self.leaves_out(label);
                continue;
            }
            let (text, mark) = self.spans(std::slice::from_ref(s), &wanted, None, as_it_is);
            let (at, was_named) = label_at.unwrap_or((template.len(), false));
            if at == template.len() || is_named && !was_named {
                template.truncate(at);
                let _ = write!(template, "<{label}>");
            }
            label_at = Some((at, was_named || is_named));
            self.address_values.push((label, text.clone(), mark));
            out.push_str(&text);
        }
        let mut sep = if out.contains('?') { '&' } else { '?' };
        for p in &a.params {
            let name = plain_words::decoded(&p.name);
            if p.is_optional && p.stands.is_some() {
                self.leaves_out(name);
                continue;
            }
            let (text, mark) = self.param(p);
            let _ = write!(out, "{sep}{}={text}", p.name);
            let _ = match p.unknown.is_some() {
                true => write!(template, "{sep}{name}=<{name}>"),
                false => write!(template, "{sep}{name}={}", plain_words::decoded(&text)),
            };
            let text = plain_words::decoded(&text);
            self.address_values.push((name, text, mark));
            sep = '&';
        }
        // A record states a path the page wrote without an origin as it was written.
        self.template = template;
        self.address = if out.starts_with('/') && !out.starts_with("//") {
            format!("{}{out}", a.partition)
        } else {
            out
        };
    }

    fn leaves_out(&mut self, name: String) {
        let said = plain_words::LEFT_OUT.to_owned();
        self.address_values.push((name, said, Mark::LeftOut));
    }

    /// A request with no address yet and no body, whose known values are `known`, in a record of `origin`.
    fn begun(method: &str, known: Mark, origin: &str) -> RequestText {
        RequestText {
            method: method.to_owned(),
            address: String::new(),
            template: String::new(),
            address_values: Vec::new(),
            headers: Vec::new(),
            body: None,
            body_lines: Vec::new(),
            members: Vec::new(),
            is_message: false,
            inputs: Vec::new(),
            adds: None,
            known,
            origin: origin.to_owned(),
            names: Names::default(),
        }
    }

    /// What a value the request fixes is marked as.
    pub fn known(&self) -> Mark {
        self.known
    }

    pub fn new(a: &ApiRow) -> RequestText {
        let mut r = RequestText::begun("", Mark::Computed, &a.partition);
        r.compose_method(a);
        r.compose_address(a);
        for h in &a.headers {
            r.compose_header(a, h);
        }
        if let Some(b) = &a.body {
            r.take_body(b);
        }
        r
    }

    /// A request the person's page sent by `method`, as it last sent it.
    pub fn observed(method: &str, o: &ObservedRequest) -> RequestText {
        let mut r = RequestText::begun(method, Mark::Seen, "");
        let own = |(n, v): &(String, String)| (n.clone(), v.clone(), Mark::Seen);
        r.headers = o.headers.iter().map(own).collect();
        r.address.clone_from(&o.address);
        let mut sep = '?';
        for p in &o.params {
            let value = &p.examples.first().expect("a sent param has its value").text;
            let [name, said] = [&p.name, value].map(|of| plain_words::decoded(of));
            r.address_values.push((name, said, Mark::Seen));
            // The address holds its path's own.
            if p.location == Location::Query {
                let _ = write!(r.address, "{sep}{}={value}", p.name);
                sep = '&';
            }
        }
        r.template.clone_from(&r.address);
        if let Some(b) = &o.body {
            r.take_body(b);
        }
        r
    }

    /// The body and the Content-Type it states, where no header of the request does.
    fn take_body(&mut self, b: &Body) {
        let r = self;
        if let Some(m) = &b.mime
            && !r
                .headers
                .iter()
                .any(|(n, _, _)| n.eq_ignore_ascii_case("content-type"))
        {
            r.headers
                .push(("content-type".to_owned(), m.clone(), r.known));
        }
        match &b.content {
            BodyContent::Sent(s) => {
                r.body_lines.push(Line {
                    mark: Some(r.known),
                    text: format!("base64 {}", base64_encode(s)),
                });
                r.body = Some(Payload::Bytes(s.clone()));
            }
            BodyContent::Composed(c) => r.compose_body(c, b.mime.as_deref()),
        }
    }

    /// The headers a request can carry: a page's name that is no HTTP token has none of the formats below.
    fn sendable(&self) -> impl Iterator<Item = (&String, &String)> {
        let token = |c: u8| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c);
        self.headers
            .iter()
            .filter(move |(n, _, _)| !n.is_empty() && n.bytes().all(token))
            .map(|(n, v, _)| (n, v))
    }

    /// The headers that the browser has beside those of the page: the values of its cookies are the person's own, and no part of a copy.
    fn added(&self) -> Vec<(&'static str, String)> {
        let Some(adds) = &self.adds else {
            return Vec::new();
        };
        let named = |name: &String| match &name[..] {
            "" => "<value>".to_owned(),
            name => format!("{name}=<value of {name}>"),
        };
        let cookies: Vec<String> = adds.cookies.iter().map(named).collect();
        let all = [
            ("Origin", adds.origin.clone()),
            ("Referer", adds.referer.clone()),
            ("Cookie", (!cookies.is_empty()).then(|| cookies.join("; "))),
        ];
        let all = all.into_iter();
        all.filter_map(|(name, value)| Some((name, value?)))
            .collect()
    }

    /// Fetch §5.4 Request class's `credentials`, where the page's is not what a script has that states none.
    fn credentials(&self) -> Option<&'static str> {
        let adds = self.adds.as_ref()?;
        let rest = self.address.strip_prefix(&adds.page_origin);
        let is_own = rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']));
        match (adds.is_credentialed, is_own) {
            (true, false) => Some("include"),
            (false, true) => Some("omit"),
            _ => None,
        }
    }

    pub fn curl(&self) -> String {
        let mut c = format!("curl --globoff {}", shell(&self.address));
        if self.method != "GET" || self.body.is_some() {
            let _ = write!(c, " \\\n  -X {}", shell(&self.method));
        }
        for (name, value) in self.sendable() {
            // curl takes `name:` as an order to leave the header out and `name;` as one with no value.
            let header = if value.is_empty() {
                format!("{name};")
            } else {
                format!("{name}: {value}")
            };
            let _ = write!(c, " \\\n  -H {}", shell(&header));
        }
        for (name, value) in self.added() {
            let _ = write!(c, " \\\n  -H {}", shell(&format!("{name}: {value}")));
        }
        match &self.body {
            None => {}
            Some(Payload::Text(t)) => {
                let _ = write!(c, " \\\n  --data-raw {}", shell(t));
            }
            Some(Payload::Bytes(b)) => {
                let _ = write!(
                    c,
                    " \\\n  --data-binary @<(printf %s {} | base64 -d)",
                    shell(&base64_encode(b))
                );
            }
        }
        c
    }

    pub fn fetch(&self) -> String {
        // The address is a page's text, which ends no comment that has it as a literal.
        let mut c = match &self.adds {
            Some(adds) => format!(
                "// Run it on a page of {}, by which the browser sets Origin, Referer and the cookies.\n",
                script(&adds.page_origin)
            ),
            None => String::new(),
        };
        let _ = write!(
            c,
            "fetch({}, {{\n  method: {}",
            script(&self.address),
            script(&self.method)
        );
        if let Some(credentials) = self.credentials() {
            let _ = write!(c, ",\n  credentials: \"{credentials}\"");
        }
        let headers: Vec<String> = self
            .sendable()
            .map(|(n, v)| format!("    [{}, {}]", script(n), script(v)))
            .collect();
        if !headers.is_empty() {
            let _ = write!(c, ",\n  headers: [\n{}\n  ]", headers.join(",\n"));
        }
        match &self.body {
            None => {}
            Some(Payload::Text(t)) => {
                let _ = write!(c, ",\n  body: {}", script(t));
            }
            Some(Payload::Bytes(b)) => {
                let _ = write!(
                    c,
                    ",\n  body: Uint8Array.from(atob({}), (c) => c.charCodeAt(0))",
                    script(&base64_encode(b))
                );
            }
        }
        c + "\n})"
    }

    /// The HTTP/1.1 message, or None where the address has no host to send it to. A body with a placeholder states no
    /// length, since filling it in changes it, and one of bytes is no text.
    pub fn http(&self) -> Option<String> {
        let (_, rest) = self.address.split_once("://")?;
        let at = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (host, path) = rest.split_at(at);
        let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
        let path = path.split('#').next().unwrap_or_default();
        let line = |s: &str| s.replace(['\r', '\n'], " ");
        let slash = if path.starts_with('/') { "" } else { "/" };
        let mut m = format!(
            "{} {slash}{} HTTP/1.1\r\nHost: {}\r\n",
            line(&self.method),
            line(path),
            line(host)
        );
        for (n, v) in self.sendable() {
            let _ = write!(m, "{n}: {}\r\n", line(v));
        }
        for (name, value) in self.added() {
            let _ = write!(m, "{name}: {}\r\n", line(&value));
        }
        let Some(Payload::Text(t)) = &self.body else {
            return self.body.is_none().then(|| m + "\r\n");
        };
        if !self
            .body_lines
            .iter()
            .any(|l| matches!(l.mark, Some(Mark::Unknown | Mark::Made)))
        {
            let _ = write!(m, "Content-Length: {}\r\n", t.len());
        }
        Some(format!("{m}\r\n{t}"))
    }
}

/// `s` as one word of a shell's command line. A control character, which a terminal may act on as it is pasted, is written
/// as an escape in the quotes bash and zsh read escapes in; a line break in plain quotes runs nothing.
fn shell(s: &str) -> String {
    if !s.chars().any(|c| c.is_control() && c != '\n') {
        return format!("'{}'", s.replace('\'', "'\\''"));
    }
    let mut out = String::from("$'");
    for c in s.chars() {
        match c {
            '\'' => out.push_str("\\'"),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() && c.is_ascii() => {
                let _ = write!(out, "\\{:03o}", c as u32);
            }
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out + "'"
}

/// `s` as a JavaScript string literal, whose every line terminator and control character is an escape.
fn script(s: &str) -> String {
    let mut out = String::new();
    for c in quoted(s).chars() {
        if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') {
            let _ = write!(out, "\\u{:04x}", c as u32);
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record_detail::tests_unknown;
    use apiclient_view::body::Name;
    use apiclient_view::surface::{Example, Provenance};

    /// What was read from `source`, or from the member `role` of one reply.
    fn unknown(source: &str, text: Option<&str>) -> Span {
        let path: &[&str] = if source == ROLE { &["role"] } else { &[] };
        Span {
            text: text.map(str::to_owned),
            unknown: Some(tests_unknown(false, source, path)),
            ..Span::default()
        }
    }

    fn known(text: &str) -> Span {
        Span::own(text)
    }

    fn node(depth: usize, name: Option<&str>, value: NodeValue) -> Node {
        Node {
            depth,
            name: name.map(|n| Name {
                text: n.to_owned(),
                spans: Vec::new(),
            }),
            wire: None,
            member: None,
            packed: Vec::new(),
            may_be_text: None,
            value,
            is_open: false,
            submitter: false,
            filename: None,
            content_type: None,
        }
    }

    fn leaf(kind: LeafKind, spans: Vec<Span>) -> NodeValue {
        NodeValue::Leaf(Box::new(Leaf {
            kind,
            example_kind: None,
            spans,
            domain: Domain::default(),
            others: Vec::new(),
        }))
    }

    fn record(mime: &str, encoding: Encoding, nodes: Vec<Node>) -> ApiRow {
        let mut a = crate::record_detail::tests_row();
        a.method = Span::own("POST");
        a.address = vec![Span::own("/api/users/42")];
        a.body = Some(Body {
            mime: Some(mime.to_owned()),
            content: BodyContent::Composed(Composed { encoding, nodes }),
        });
        a
    }

    const ROLE: &str = "reply 1 to GET https://a.test/api/orders";

    /// A JSON body is written a value a line, an unknown with no example as a placeholder named after its member.
    #[test]
    fn a_json_body_with_a_value_to_fill_in() {
        let a = record(
            "application/json",
            Encoding::Json,
            vec![
                node(0, None, NodeValue::Object(4)),
                node(
                    1,
                    Some("role"),
                    leaf(LeafKind::Unknown, vec![unknown(ROLE, None)]),
                ),
                node(1, Some("page"), leaf(LeafKind::Number, vec![known("1")])),
                node(1, Some("tags"), NodeValue::Array(2)),
                node(2, None, leaf(LeafKind::String, vec![known("a\"\n")])),
                node(
                    2,
                    None,
                    leaf(
                        LeafKind::String,
                        vec![known("u-"), unknown(ROLE, Some("x'y"))],
                    ),
                ),
                node(1, Some("none"), NodeValue::Object(0)),
            ],
        );
        let r = RequestText::new(&a);
        assert_eq!(
            r.body,
            Some(Payload::Text(
                r#"{"role":"<role>","page":1,"tags":["a\"\n","u-x'y"],"none":{}}"#.to_owned()
            ))
        );
        let marks: Vec<_> = r.body_lines.iter().filter_map(|l| l.mark).collect();
        assert_eq!(
            marks,
            [Mark::Unknown, Mark::Computed, Mark::Computed, Mark::Example]
        );
        let inputs: Vec<_> = r
            .inputs
            .iter()
            .map(|i| (i.name.as_str(), &i.from))
            .collect();
        assert_eq!(inputs[0].0, "role");
        assert_eq!(inputs[1].0, "tags");
        assert!(r.curl().contains("'\\''"), "{}", r.curl());
        assert!(!r.http().expect("a host").contains("Content-Length"));
    }

    /// Two unknowns that would be called alike are told apart, and a form's text escapes the page's bytes and not a
    /// placeholder.
    #[test]
    fn a_form_body() {
        let hole = |source: &str| leaf(LeafKind::String, vec![unknown(source, None)]);
        let a = record(
            "application/x-www-form-urlencoded",
            Encoding::Form,
            vec![
                node(0, None, NodeValue::Fields(3)),
                node(1, Some("a b"), leaf(LeafKind::String, vec![known("1&2")])),
                node(1, Some("k"), hole("location.hash")),
                node(1, Some("k"), hole("window.name")),
            ],
        );
        let r = RequestText::new(&a);
        assert_eq!(
            r.body,
            Some(Payload::Text("a+b=1%262&k=<k>&k=<k-2>".to_owned()))
        );
        assert_eq!(r.body_lines[0].text, "a b = 1&2");
        assert_eq!(r.inputs.len(), 2);
    }

    /// No page byte leaves the quotes a command or a script puts it in, nor reaches a terminal as a control character.
    #[test]
    fn hostile_bytes_stay_quoted() {
        assert_eq!(shell("a'; rm -rf ~ #"), "'a'\\''; rm -rf ~ #'");
        assert_eq!(shell("\u{1b}[201~\n'\\"), "$'\\033[201~\\n\\'\\\\'");
        assert_eq!(script("\"\u{2028}</a\n"), "\"\\\"\\u2028</a\\n\"");
        let mut a = record("text/plain", Encoding::Text, Vec::new());
        a.body = None;
        let header = |name: &str, value: &str| Header {
            name: name.to_owned(),
            value: vec![known(value)],
        };
        a.headers = vec![
            header("X-A", "1\r\nX-B: 2"),
            header("bad name", "x"),
            header("X-Empty", ""),
        ];
        let r = RequestText::new(&a);
        let http = r.http().expect("a host");
        assert!(
            http.contains("X-A: 1  X-B: 2\r\n") && !http.contains("bad name"),
            "{http}"
        );
        assert!(r.curl().contains("-H 'X-Empty;'"));
    }

    /// No request spells an unknown's source: a header is the page's bytes and a placeholder, or what the page itself sent here
    /// where that fits.
    #[test]
    fn an_unknown_header_is_a_field() {
        let mut a = record("text/plain", Encoding::Text, Vec::new());
        a.body = None;
        a.method = unknown("window.name", None);
        let unknown = |source: &str| unknown(source, None);
        let header = |name: &str, value: Vec<Span>| Header {
            name: name.to_owned(),
            value,
        };
        a.headers = vec![
            header(
                "Authorization",
                vec![known("OAuth "), unknown("location.hash")],
            ),
            header("Client-ID", vec![unknown("location.search")]),
        ];
        a.sent_here.headers = vec![
            ("client-id".to_owned(), "k1".to_owned()),
            ("authorization".to_owned(), "Bearer x".to_owned()),
        ];
        let r = RequestText::new(&a);
        let text = |(n, v, m): &(String, String, Mark)| (format!("{n}: {v}"), *m);
        assert_eq!(
            r.headers.iter().map(text).collect::<Vec<_>>(),
            [
                (
                    "Authorization: OAuth <Authorization>".to_owned(),
                    Mark::Unknown
                ),
                ("Client-ID: k1".to_owned(), Mark::Seen),
            ]
        );
        assert_eq!(r.method, "<method>");
        for copy in [r.curl(), r.fetch(), r.http().expect("a host")] {
            assert!(
                !copy.contains("location") && !copy.contains("window"),
                "{copy}"
            );
        }
        a.sent_here.method = Some("POST".to_owned());
        assert_eq!(RequestText::new(&a).method, "POST");
    }

    /// A part no code names is labelled by what is before it or by where it comes from, and those that touch are one. The address that is copied
    /// and sent keeps a placeholder for each.
    #[test]
    fn an_unnamed_part_of_an_address() {
        for (many, one) in [
            ("alerts", Some("alert id")),
            ("companies", Some("company id")),
            ("boxes", Some("box id")),
            ("status", None),
            ("address", None),
            ("me", None),
        ] {
            assert_eq!(one_of(many).as_deref(), one);
            let name = one.unwrap_or("value");
            assert_eq!(part_name(&format!("{many} value")), name);
        }
        let mut a = record("text/plain", Encoding::Text, Vec::new());
        a.body = None;
        let hole = |source: &str| Span {
            text: None,
            unknown: Some(tests_unknown(false, source, &[])),
            ..Span::default()
        };
        for (address, template) in [
            (
                vec![
                    Span::own("https://b.test"),
                    hole("location.pathname"),
                    hole("x"),
                ],
                "https://b.test<path>",
            ),
            (
                vec![Span::own("/search"), hole("location.search")],
                "/search<query>",
            ),
            (
                vec![
                    Span::own("/orders/"),
                    hole("x"),
                    hole("x"),
                    Span::own("/of/"),
                    hole("x"),
                ],
                "/orders/<order id>/of/<value>",
            ),
            (vec![Span::own("/a?page="), hole("x")], "/a?page=<page>"),
        ] {
            let holes = address.iter().filter(|of| of.unknown.is_some()).count();
            a.address = address;
            let r = RequestText::new(&a);
            assert_eq!(r.template, template);
            assert_eq!(r.address_values.len(), holes);
        }
    }

    /// The query joins the address, each param's example in place, and a path hole is called by its member.
    #[test]
    fn an_address() {
        let mut a = record("text/plain", Encoding::Text, Vec::new());
        a.body = None;
        let id = tests_unknown(false, ROLE, &["user", "id"]);
        a.address = vec![
            Span::own("/api/users/"),
            Span {
                text: None,
                unknown: Some(id),
                ..Span::default()
            },
        ];
        a.params = vec![Param {
            name: "limit".to_owned(),
            location: Location::Query,
            unknown: None,
            examples: vec![Example {
                text: "20".to_owned(),
                provenance: Provenance::Observed,
            }],
            stands: None,
            is_optional: false,
            domain: Domain::default(),
        }];
        assert_eq!(
            RequestText::new(&a).address,
            "https://a.test/api/users/<id>?limit=20"
        );
    }

    /// A parameter is left out as a whole, whatever signs the names and the texts of its other parts have.
    #[test]
    fn a_parameter_of_several_parts_is_left_out() {
        let mut a = record("text/plain", Encoding::Text, Vec::new());
        a.body = None;
        let hole = |called: &str, is_optional| Span {
            unknown: Some(Unknown::default()),
            called: Some(called.to_owned()),
            stands: Some(Stands {
                text: "x/y".to_owned(),
                why: Why::Made,
            }),
            is_optional,
            ..Span::default()
        };
        a.address = vec![
            Span::own("/i?of="),
            hole("a/b", false),
            Span::own("="),
            hole("c", true),
        ];
        let of = RequestText::new(&a);
        assert_eq!(
            (&of.address[..], &of.template[..]),
            ("https://a.test/i", "/i")
        );
    }
}
