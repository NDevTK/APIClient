//! A recorded request written out as one a person can send: its address, its headers and its body in the body's own
//! format, and the same as a curl command, a fetch() call and an HTTP message. A value the run did not determine stands as
//! its example, or, with none, as a placeholder `<name>` that says it has to be filled in; nothing is made up. The values
//! are the page's and its servers' bytes, so every format quotes them.

use std::fmt::Write as _;

use apiclient_view::body::{
    ByteSpan, Composed, Encoding, Leaf, LeafKind, Node, NodeValue, Span, Wire,
};
use apiclient_view::endpoint::ObservedRequest;
use apiclient_view::surface::{ApiRow, Body, BodyContent, Domain, Header, Param, Provenance, Root};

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
    /// Nothing the run saw says what it is.
    Unknown,
}

impl Mark {
    pub fn word(self) -> &'static str {
        match self {
            Mark::Seen => "seen",
            Mark::Computed => "computed",
            Mark::Example => "example",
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
    pub others: Vec<String>,
}

/// One line of the body as the panel shows it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Line {
    pub mark: Option<Mark>,
    pub text: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Payload {
    Text(String),
    /// Base64 of bytes that are no text.
    Bytes(String),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RequestText {
    pub method: String,
    pub address: String,
    /// The address as a list labels it, every part the page does not fix by a name (`unnamed_part`), an example or not.
    pub template: String,
    /// The mark of each address part a param is, with its name.
    pub address_values: Vec<(String, String, Mark)>,
    /// Each header with its value and the value's mark.
    pub headers: Vec<(String, String, Mark)>,
    /// Where the name of each header comes from that has none before the page's code runs, which no request here carries.
    pub nameless: Vec<String>,
    pub body: Option<Payload>,
    pub body_lines: Vec<Line>,
    pub inputs: Vec<Input>,
    known: Mark,
    origin: String,
    /// What each input was to be called and its source's spelling, beside `inputs`.
    asked: Vec<(String, String)>,
}

/// `s` in a JSON string's quotes.
fn quoted(s: &str) -> String {
    serde_json::Value::from(s).to_string()
}

/// `s` as it stands between a JSON string's quotes.
fn json_inner(s: &str) -> String {
    let q = quoted(s);
    q[1..q.len() - 1].to_owned()
}

/// `s` as application/x-www-form-urlencoded writes a name or a value.
fn form_encoded(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn as_it_is(s: &str) -> String {
    s.to_owned()
}

/// What a reader calls the part of an address after `part`, which the page's code names nothing: one of them by its
/// identifier where `part` reads as a plural. A guess about the page, so a label and never a request's text.
pub fn unnamed_part(part: &str) -> String {
    let one = if let Some(stem) = part.strip_suffix("ies") {
        Some(format!("{stem}y"))
    } else if ["sses", "xes", "ches", "shes"]
        .iter()
        .any(|e| part.ends_with(e))
    {
        part.strip_suffix("es").map(str::to_owned)
    } else if ["ss", "us", "is"].iter().any(|e| part.ends_with(e)) {
        None
    } else {
        part.strip_suffix('s').map(str::to_owned)
    };
    match one.filter(|o| o.len() > 1) {
        Some(one) => format!("{one} id"),
        None => format!("{part} value"),
    }
}

/// The spelling of what the code reads of the source `root` in an address's hole `text`, which spells the source without
/// its braces and the read behind it: `{state.user.id}` of `{state}` is `{state}.user.id`.
pub fn hole_source(text: &str, root: &str) -> String {
    let bare = |s: &str| s.trim_start_matches('{').trim_end_matches('}').to_owned();
    let source = bare(root);
    match bare(text).strip_prefix(&source) {
        Some(read) if !read.is_empty() => format!("{{{source}}}{read}"),
        _ => root.to_owned(),
    }
}

/// The last member a source's spelling names, or None: `{state}.user.id` ends in `id`, and a reply's percent-encoded
/// address in none.
fn last_member(shape: &str) -> Option<String> {
    let at = shape.rfind(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-' || c == ']'))?;
    if shape[at..].starts_with('%') {
        return None;
    }
    let name = shape[at + 1..].trim_end_matches(']');
    (!name.is_empty()).then(|| name.to_owned())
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
    /// The name of the input whose source is spelled `shape`, `wanted` unless another input has it: noted among the
    /// inputs where it is a new one.
    fn input(
        &mut self,
        wanted: &str,
        shape: &str,
        make: impl FnOnce(String, String) -> Input,
    ) -> String {
        let held = |(w, s): &(String, String)| w == wanted && s == shape;
        if let Some(k) = self.asked.iter().position(held) {
            return self.inputs[k].name.clone();
        }
        let mut name = wanted.to_owned();
        let mut k = 2;
        while self.inputs.iter().any(|i| i.name == name) {
            name = format!("{wanted}-{k}");
            k += 1;
        }
        let from = plain_words::source(shape, &self.origin);
        self.inputs.push(make(name.clone(), from));
        self.asked.push((wanted.to_owned(), shape.to_owned()));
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
            let name = self.input(wanted, &u.shape, |name, from| Input {
                name,
                kind: leaf.map(|l| l.kind),
                from,
                attacker: matches!(u.root, Root::Attacker(_)),
                example: s.text.clone(),
                domain: leaf.map(|l| l.domain.clone()).unwrap_or_default(),
                others: leaf.map(|l| l.others.clone()).unwrap_or_default(),
            });
            match &s.text {
                Some(t) => {
                    out.push_str(&write(t));
                    if mark != Mark::Unknown {
                        mark = Mark::Example;
                    }
                }
                None => {
                    let _ = write!(out, "<{name}>");
                    mark = Mark::Unknown;
                }
            }
        }
        (out, mark)
    }

    /// A leaf as JSON writes it: a text in quotes, an unknown whose type nothing says as its bare placeholder.
    fn json_leaf(&mut self, leaf: &Leaf, wanted: &str) -> (String, Mark) {
        let kind = match leaf.kind {
            LeafKind::Unknown => leaf.example_kind.unwrap_or(LeafKind::Unknown),
            k => k,
        };
        let text = matches!(kind, LeafKind::String | LeafKind::File)
            || leaf.spans.iter().any(|s| s.unknown.is_none()) && kind == LeafKind::Unknown;
        if text {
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
            Some(m) if m.spans.is_empty() => (Some(m.text.clone()), m.text.clone()),
            Some(m) => {
                let (s, _) = self.spans(&m.spans, "name", None, as_it_is);
                (Some(s.clone()), s.trim_matches(['<', '>']).to_owned())
            }
        }
    }

    /// The JSON text of `b`, a value a line and two spaces a level.
    fn json(&mut self, b: &Composed) -> Vec<Line> {
        struct Open {
            left: usize,
            close: char,
            name: String,
        }
        let mut open: Vec<Open> = Vec::new();
        let mut lines = Vec::new();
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
            }
            let mut mark = None;
            let container = match &n.value {
                NodeValue::Object(k) | NodeValue::Fields(k) => Some((*k, '{', '}')),
                NodeValue::Array(k) => Some((*k, '[', ']')),
                // JSON text holds none of these, and their encodings are written elsewhere.
                NodeValue::Bytes(_) | NodeValue::Message(_) | NodeValue::Frames(_) => None,
                NodeValue::Leaf(leaf) => {
                    let (s, m) = self.json_leaf(leaf, &wanted);
                    text.push_str(&s);
                    mark = Some(m);
                    None
                }
            };
            if let Some((k, start, end)) = container {
                text.push(start);
                if k == 0 {
                    text.push(end);
                } else {
                    open.push(Open {
                        left: k,
                        close: end,
                        name: wanted,
                    });
                    lines.push(Line { mark, text });
                    continue;
                }
            }
            if comma {
                text.push(',');
            }
            lines.push(Line { mark, text });
            while open.last().is_some_and(|o| o.left == 0) {
                let o = open.pop().expect("one is open");
                let mut text = "  ".repeat(open.len());
                text.push(o.close);
                if open.last().is_some_and(|p| p.left > 0) {
                    text.push(',');
                }
                lines.push(Line { mark: None, text });
            }
        }
        lines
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
        use base64::Engine as _;
        let b64 = base64::engine::general_purpose::STANDARD;
        let mut all = Some(Vec::new());
        let mut at = 0u64;
        for s in spans {
            let bytes = s.base64.as_deref().and_then(|b| b64.decode(b).ok());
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
                self.input(&range, &u.shape, |name, from| Input {
                    name,
                    kind: None,
                    from,
                    attacker: matches!(u.root, Root::Attacker(_)),
                    example: s.base64.is_some().then(|| hex.trim_end().to_owned()),
                    domain: s.domain.clone(),
                    others: Vec::new(),
                });
            }
            match (&mut all, bytes) {
                (Some(v), Some(b)) => v.extend(b),
                _ => all = None,
            }
            at = end;
        }
        match all {
            Some(v) => Payload::Bytes(b64.encode(v)),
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
                use base64::Engine as _;
                self.body_lines = self.wire(b);
                let b64 = base64::engine::general_purpose::STANDARD;
                self.body = Some(match (wire_body::encode(b), b.encoding) {
                    (Some(v), Encoding::GrpcText) => Payload::Text(b64.encode(v)),
                    (Some(v), _) => Payload::Bytes(b64.encode(v)),
                    (None, _) => {
                        let lines = self.body_lines.iter().map(|l| l.text.as_str());
                        Payload::Text(lines.collect::<Vec<_>>().join("\n"))
                    }
                });
                return;
            }
            (Encoding::Json, _) => {
                self.body_lines = self.json(b);
                self.body_lines
                    .iter()
                    .map(|l| l.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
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

    /// The value a param stands as, an unknown one with no example as its placeholder.
    fn param(&mut self, p: &Param, wanted: &str, spelling: &str, attacker: bool) -> (String, Mark) {
        let example = p.examples.first().map(|e| e.text.clone());
        if p.value_class != "unknown" {
            return (example.unwrap_or_default(), self.known);
        }
        let name = self.input(wanted, spelling, |name, from| Input {
            name,
            kind: None,
            from,
            attacker,
            example: example.clone(),
            domain: p.domain.clone(),
            others: p.examples.iter().skip(1).map(|e| e.text.clone()).collect(),
        });
        match example {
            Some(e) => (e, Mark::Example),
            None => (format!("<{name}>"), Mark::Unknown),
        }
    }

    /// The method: the one the page itself sends here by where the page's code takes it from elsewhere, else a placeholder.
    fn compose_method(&mut self, a: &ApiRow) {
        if a.method_known() {
            return;
        }
        let sent = a.sent_here.method.clone();
        let name = self.input("method", &a.method, |name, from| Input {
            name,
            kind: None,
            from,
            attacker: false,
            example: sent.clone(),
            domain: Domain::default(),
            others: Vec::new(),
        });
        self.method = sent.unwrap_or_else(|| format!("<{name}>"));
    }

    /// The header `h` of `a`. One whose unknown has no value stands as the page itself sent it here, where it did.
    fn compose_header(&mut self, a: &ApiRow, h: &Header) {
        if h.name.contains(['{', '(']) {
            self.nameless
                .push(plain_words::source(&h.name, &self.origin));
            return;
        }
        let own = |(n, _): &&(String, String)| n.eq_ignore_ascii_case(&h.name);
        let root = a.attacker.iter().flat_map(|r| &r.headers).any(|r| own(&r));
        let sent = a.sent_here.headers.iter().find(own);
        let sent = sent.map(|(_, v)| v).filter(|v| fits(&h.value, v));
        let (value, mut mark) = self.spans(&h.value, &h.name, None, as_it_is);
        for i in self.inputs.iter_mut().filter(|i| i.name == h.name) {
            i.attacker |= root;
            if mark == Mark::Unknown {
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
        // The last part of the path the page's own bytes name.
        let mut part = "address";
        for s in &a.address_spans {
            let (attacker, spelling) = match &s.root {
                Root::Literal => {
                    out.push_str(&s.text);
                    template.push_str(&s.text);
                    let named = |p: &&str| p.contains(char::is_alphanumeric);
                    part = s.text.rsplit('/').find(named).unwrap_or(part);
                    continue;
                }
                Root::Attacker(r) => (true, r.as_str()),
                Root::Other(r) => (false, r.as_str()),
                Root::Unsourced => (false, s.text.as_str()),
            };
            let hole = s.text.trim_start_matches('{').trim_end_matches('}');
            let spelling = &hole_source(&s.text, spelling);
            // A hole is called by the member its source names, or else after the part of the path before it.
            let argument = |m: &String| spelling.contains("orphan") && m.starts_with("arg");
            let member = last_member(spelling).filter(|m| !argument(m));
            let label = member.clone().unwrap_or_else(|| unnamed_part(part));
            let wanted = member.unwrap_or_else(|| format!("{part}-value"));
            let of = |p: &&Param| p.location == "path" && p.name == hole;
            let (text, mark) = match a.params.iter().find(of) {
                Some(p) => self.param(p, &wanted, spelling, attacker),
                None => (format!("<{wanted}>"), Mark::Unknown),
            };
            let _ = write!(template, "<{label}>");
            self.address_values.push((wanted, text.clone(), mark));
            out.push_str(&text);
        }
        let mut sep = if out.contains('?') { '&' } else { '?' };
        for p in a.params.iter().filter(|p| p.location == "query") {
            let (text, mark) =
                self.param(p, &p.name, &format!("the query param {}", p.name), false);
            let _ = write!(out, "{sep}{}={text}", p.name);
            let _ = if p.value_class == "unknown" {
                write!(template, "{sep}{0}=<{0}>", p.name)
            } else {
                write!(template, "{sep}{}={text}", p.name)
            };
            self.address_values.push((p.name.clone(), text, mark));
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

    /// A request with no address yet and no body, whose known values are `known`, in a record of `origin`.
    fn begun(method: &str, known: Mark, origin: &str) -> RequestText {
        RequestText {
            method: method.to_owned(),
            address: String::new(),
            template: String::new(),
            address_values: Vec::new(),
            headers: Vec::new(),
            nameless: Vec::new(),
            body: None,
            body_lines: Vec::new(),
            inputs: Vec::new(),
            known,
            origin: origin.to_owned(),
            asked: Vec::new(),
        }
    }

    /// What a value the request fixes is marked as.
    pub fn known(&self) -> Mark {
        self.known
    }

    pub fn new(a: &ApiRow) -> RequestText {
        let known = if a.provenance == Provenance::Observed {
            Mark::Seen
        } else {
            Mark::Computed
        };
        let mut r = RequestText::begun(&a.method, known, &a.partition);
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
            r.address_values
                .push((p.name.clone(), value.clone(), Mark::Seen));
            // The address holds its path's own.
            if p.location == "query" {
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
                    text: format!("base64 {s}"),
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
        match &self.body {
            None => {}
            Some(Payload::Text(t)) => {
                let _ = write!(c, " \\\n  --data-raw {}", shell(t));
            }
            Some(Payload::Bytes(b)) => {
                let _ = write!(
                    c,
                    " \\\n  --data-binary @<(printf %s {} | base64 -d)",
                    shell(b)
                );
            }
        }
        c
    }

    pub fn fetch(&self) -> String {
        let mut c = format!(
            "fetch({}, {{\n  method: {}",
            script(&self.address),
            script(&self.method)
        );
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
                    script(b)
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
        let Some(Payload::Text(t)) = &self.body else {
            return self.body.is_none().then(|| m + "\r\n");
        };
        if !self
            .body_lines
            .iter()
            .any(|l| l.mark == Some(Mark::Unknown))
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
    use apiclient_view::body::{Name, Unknown};
    use apiclient_view::surface::{Body, Example};

    fn unknown(shape: &str, text: Option<&str>) -> Span {
        Span {
            text: text.map(str::to_owned),
            unknown: Some(Unknown {
                root: Root::Other(shape.to_owned()),
                shape: shape.to_owned(),
            }),
        }
    }

    fn known(text: &str) -> Span {
        Span {
            text: Some(text.to_owned()),
            unknown: None,
        }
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
        a.method = "POST".to_owned();
        a.body = Some(Body {
            mime: Some(mime.to_owned()),
            content: BodyContent::Composed(Composed { encoding, nodes }),
        });
        a
    }

    const ROLE: &str = "{http%3A%2F%2Fa.test%2Fapi%2Forders}.JSON.parse().role";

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
                "{\n  \"role\": <role>,\n  \"page\": 1,\n  \"tags\": [\n    \"a\\\"\\n\",\n    \"u-x'y\"\n  ],\n  \"none\": {}\n}"
                    .to_owned()
            ))
        );
        let marks: Vec<_> = r.body_lines.iter().filter_map(|l| l.mark).collect();
        assert_eq!(
            marks,
            [Mark::Unknown, Mark::Seen, Mark::Seen, Mark::Example]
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
        let hole = |shape: &str| leaf(LeafKind::String, vec![unknown(shape, None)]);
        let a = record(
            "application/x-www-form-urlencoded",
            Encoding::Form,
            vec![
                node(0, None, NodeValue::Fields(3)),
                node(1, Some("a b"), leaf(LeafKind::String, vec![known("1&2")])),
                node(1, Some("k"), hole("{location.hash}")),
                node(1, Some("k"), hole("{window.name}")),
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

    /// No request spells the engine's name of an unknown: a header is the page's bytes and a placeholder, or what the page
    /// itself sent here where that fits, and one with no name yet is told apart.
    #[test]
    fn an_unknown_header_is_a_field() {
        let mut a = record("text/plain", Encoding::Text, Vec::new());
        a.body = None;
        a.method = "{o(ob@1f#1).method}.normalize a method()".to_owned();
        let unknown = |shape: &str| unknown(shape, None);
        let header = |name: &str, value: Vec<Span>| Header {
            name: name.to_owned(),
            value,
        };
        a.headers = vec![
            header("Authorization", vec![known("OAuth "), unknown("{f.arg0}")]),
            header("Client-ID", vec![unknown("{o(ob@1f#1).id}")]),
            header("{o(ob@1f#1)}.[[Keys]]", vec![unknown("{f.arg1}")]),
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
        assert_eq!((&r.method[..], r.nameless.len()), ("<method>", 1));
        for copy in [r.curl(), r.fetch(), r.http().expect("a host")] {
            assert!(!copy.contains("ob@") && !copy.contains("arg"), "{copy}");
        }
        a.sent_here.method = Some("POST".to_owned());
        assert_eq!(RequestText::new(&a).method, "POST");
    }

    /// A part no code names is labelled by the plural before it, which is a label alone: the address that is copied and
    /// sent keeps a placeholder of its own.
    #[test]
    fn an_unnamed_part_of_an_address() {
        for (part, label) in [
            ("alerts", "alert id"),
            ("companies", "company id"),
            ("boxes", "box id"),
            ("status", "status value"),
            ("address", "address value"),
            ("me", "me value"),
        ] {
            assert_eq!(unnamed_part(part), label);
        }
    }

    /// A value read out of a reply is called by its member, and never by a piece of the reply's address.
    #[test]
    fn a_reply_members_name() {
        let reply = "http%3A%2F%2Fa.test%2Fapi%2Fme";
        let read = hole_source(&format!("{{{reply}.JSON.parse().id}}"), reply);
        assert_eq!(read, format!("{{{reply}}}.JSON.parse().id"));
        assert_eq!(last_member(&read).as_deref(), Some("id"));
        assert_eq!(hole_source(&format!("{{{reply}}}"), reply), reply);
        assert_eq!(last_member(reply), None);
        assert_eq!(
            plain_words::source(&read, "http://a.test"),
            "the reply of /api/me, field id"
        );
    }

    /// The query joins the address, each param's example in place, and a path hole is called by its member.
    #[test]
    fn an_address() {
        let mut a = record("text/plain", Encoding::Text, Vec::new());
        a.body = None;
        let hole = "{{state}.user.id}";
        a.address_spans = [
            ("/api/users/", Root::Literal),
            (hole, Root::Other("{state}.user.id".to_owned())),
        ]
        .into_iter()
        .map(|(t, root)| apiclient_view::surface::Segment {
            text: t.to_owned(),
            provenance: Provenance::Observed,
            root,
        })
        .collect();
        a.params = vec![Param {
            name: "limit".to_owned(),
            location: "query".to_owned(),
            value_class: "concrete".to_owned(),
            examples: vec![Example {
                text: "20".to_owned(),
                provenance: Provenance::Observed,
            }],
            domain: Domain::default(),
        }];
        assert_eq!(
            RequestText::new(&a).address,
            "https://a.test/api/users/<id>?limit=20"
        );
    }
}
