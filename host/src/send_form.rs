//! The solver panel's Send form: a recorded request's parts as fields a person fills in and sends as one request. The form
//! holds the record as it stood when it was opened, so what the person reads does not change under them; each field starts
//! as the value the record holds, or empty where the run saw none, and the request is composed of what the fields hold by
//! the one composer the detail and its copies use (request_text.rs).
//!
//! What the page computes of a field is made again by its own code (`again`).
//!
//! Residual. Not covered: what the page reads for a request that its visit sent, of which no span says where it is from. The next diff builds: the
//! record of the solver that is the same request. Absence shows as: a form of a sent request without "Compose".

mod again;

use std::collections::HashSet;

use apiclient_net_stack::base::json::json_reader;
use apiclient_net_stack::base::values::Value;
use apiclient_view::body::{ByteSpan, Encoding, Leaf, LeafKind, Node, NodeValue};
use apiclient_view::endpoint::ObservedRequest;
use apiclient_view::identity::Identity;
use apiclient_view::surface::{
    ApiRow, Body, BodyContent, Domain, Example, Location, MadeBy, Param,
};
use apiclient_view::unknown::{Read, Span, Stands, Unknown, Why};

use apiclient_window::Key;
use apiclient_zone::json_fields::is_unset;
use url::percent;

use crate::fetch::FetchRequest;
use crate::field_values::{FieldValues, Known};
use crate::person_send::{self, Speaker, stripped};
use crate::plain_words;
use crate::record_detail::{Act, Choice, Choices, Lines, Piece, Tone};
use crate::request_text::{
    Mark, Payload, RequestText, fits, is_made as stands_for_none, is_open, kind_word,
};
use crate::site::Site;
use crate::text_edit::TextEdit;
use crate::wire_body;

use again::Again;
pub use again::Asks;

/// Where a field's value stands in the record.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    Method,
    /// An unknown of the address up to its query, by its span.
    Path(usize),
    /// A param of the query.
    Param(usize),
    Header(usize),
    /// A leaf of the body, by its node.
    Body(usize),
    /// No part of the request, but of what the page's code makes one: see `again`.
    Read,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Field {
    place: Place,
    /// `method`, `path`, `query`, `header` or `body`.
    pub part: &'static str,
    pub name: String,
    /// None until a value is known or typed: a request holding one is not sent.
    pub value: Option<String>,
    /// Where the value it started as comes from.
    pub from: String,
    pub attacker: Option<String>,
    /// Nobody has this value: it is one of its kind, for a value that is not known.
    pub is_made: bool,
    /// It is an object of which nothing else is known.
    pub is_open: bool,
    /// The page leaves it out where it has none, and whether the request does.
    pub is_optional: bool,
    pub is_left_out: bool,
    /// Of a member of the body: how many containers of that hold it, and its kind.
    pub depth: usize,
    pub kind: &'static str,
    /// The values that it has in the endpoint's requests, and what is said before them.
    choices: Vec<Offered>,
    how: &'static str,
    /// What the page read it from, whether it is that, whole, and whether the person set it.
    reads: Vec<Read>,
    is_read: bool,
    is_set: bool,
}

impl Default for Field {
    fn default() -> Field {
        Field {
            place: Place::Method,
            part: "",
            name: String::new(),
            value: None,
            from: String::new(),
            attacker: None,
            is_made: false,
            is_open: false,
            is_optional: false,
            is_left_out: false,
            depth: 0,
            kind: "",
            choices: Vec::new(),
            how: "",
            reads: Vec::new(),
            is_read: false,
            is_set: false,
        }
    }
}

/// The request a form was opened over: one the solver recorded, or one the person's page sent.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Request {
    Recorded(Box<ApiRow>),
    Sent {
        method: String,
        request: Box<ObservedRequest>,
    },
}

impl Request {
    /// The request written out, with its placeholders where a value is not known.
    fn text(&self) -> RequestText {
        match self {
            Request::Recorded(a) => RequestText::new(a),
            Request::Sent { method, request } => RequestText::observed(method, request),
        }
    }

    fn body_mut(&mut self) -> Option<&mut Body> {
        match self {
            Request::Recorded(a) => a.body.as_mut(),
            Request::Sent { request, .. } => request.body.as_mut(),
        }
    }

    fn set_header(&mut self, k: usize, value: String) {
        match self {
            Request::Recorded(a) => {
                a.headers[k].value = vec![Span::own(value)];
            }
            Request::Sent { request, .. } => request.headers[k].1 = value,
        }
    }

    /// Whether a form's submission composed it, whose fields are written with a form's newlines.
    fn form_submitted(&self) -> bool {
        match self {
            Request::Recorded(a) => a.door == FORM_SUBMIT,
            // A navigation with a body is one.
            Request::Sent { request, .. } => {
                !request.destination.is_empty() && request.body.is_some()
            }
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SendForm {
    request: Request,
    pub fields: Vec<Field>,
    /// The objects of the body that have members of which not even the names are known, beside those that are fields.
    more: Vec<String>,
    /// The fields of a message that are not set in this request, each to be one of `fields` where the endpoint's other requests set it.
    unset: Vec<Field>,
}

/// A request a form states, ready to be judged.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Filled {
    pub method: String,
    pub address: String,
    pub headers: Vec<(String, String)>,
    /// The bytes sent.
    pub body: Option<Vec<u8>>,
}

const FIXED: &str = "written in the page's code";
const SENT: &str = "the page sent it";
const TYPED: &str = "what you typed";
const CHOSEN: &str = "what you chose";
const COMPOSES: &str = "has the page's own code make the request again, with what you change here, the present time and the present cookies";

/// `from`, where a value comes from, and that the page itself sent the one shown to this address.
fn seen_here(from: String, sent: bool) -> String {
    if sent {
        format!("{SENT} to this address; here it is {from}")
    } else {
        from
    }
}

/// Where the first unknown of `spans` comes from, and what of an attacker's is in it; `fixed` where none is unknown.
fn origin_of(spans: &[Span], origin: &str, fixed: &str) -> (String, Option<String>) {
    spans
        .iter()
        .find_map(|s| s.unknown.as_ref())
        .map_or((fixed.to_owned(), None), |u| {
            (
                plain_words::unknown(u, origin),
                plain_words::attackers(u, origin),
            )
        })
}

/// The door of a form's submission.
const FORM_SUBMIT: &str = "form-submit";

/// `v` as a submitted form states it (HTML §4.10.22.6 Converting an entry list to a list of name-value pairs, §4.10.22.8
/// Multipart form data): each newline a CR and an LF.
fn form_newlines(v: &str) -> String {
    v.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "\r\n")
}

/// The text of a value, or none where nothing stands for a part of it that is not known.
fn known(spans: &[Span]) -> Option<String> {
    spans.iter().map(Span::value).collect()
}

/// What it was read from: see `Field::reads`.
fn read_from(spans: &[Span]) -> (Vec<Read>, bool) {
    let unknowns = spans.iter().filter_map(|of| of.unknown.as_ref());
    again::reads(unknowns, spans.len())
}

/// Whether a part of it is nobody's.
fn is_made(spans: &[Span]) -> bool {
    spans
        .iter()
        .filter_map(|of| of.stands.as_ref())
        .any(stands_for_none)
}

fn json(text: &str) -> Option<Value> {
    json_reader::read(
        text.as_bytes(),
        json_reader::JSON_PARSE_RFC,
        json_reader::ABSOLUTE_MAX_DEPTH,
    )
}

/// What `value` typed for a leaf that is not known to be a string is: what it is as JSON, else a string of what was typed.
fn typed_kind(value: String) -> (LeafKind, String) {
    match json(&value) {
        Some(Value::Int(_) | Value::Double(_)) => (LeafKind::Number, value),
        Some(Value::Bool(_)) => (LeafKind::Boolean, value),
        Some(Value::None) => (LeafKind::Null, value),
        Some(Value::String(s)) => (LeafKind::String, s),
        Some(Value::Dict(_) | Value::List(_)) => (LeafKind::Json, value),
        None => (LeafKind::String, value),
    }
}

/// What a body holds.
#[derive(Default)]
struct Leaves {
    /// Each of its leaves that a person can fill in.
    fields: Vec<Field>,
    /// The name of each file and each stretch of bytes in it.
    fixed: Vec<String>,
    /// See `SendForm::more`.
    more: Vec<String>,
    unset: Vec<Field>,
    /// Whether all bytes to send are known once the fields are.
    is_whole: bool,
}

/// The text that a field of a message is, where its bytes are known and read as one.
fn text_of(n: &Node, spans: &[ByteSpan]) -> Option<String> {
    let is_known = spans.iter().all(|of| of.bytes.is_some());
    n.may_be_text
        .clone()
        .filter(|_| is_known && n.wire.is_some())
}

/// The leaves of a body, a value that no source chose from `fixed`.
fn leaves(body: Option<&Body>, origin: &str, fixed: &str) -> Leaves {
    let mut all = Leaves {
        is_whole: true,
        ..Leaves::default()
    };
    if let Some(BodyContent::Composed(c)) = body.map(|b| &b.content) {
        // The name a leaf is shown under: its own, or that of the nearest member above it.
        let mut path: Vec<(usize, String)> = Vec::new();
        for (k, n) in c.nodes.iter().enumerate() {
            while path.last().is_some_and(|(d, _)| *d >= n.depth) {
                path.pop();
            }
            let own = wire_body::label(n);
            let above = path.iter().map(|(_, m)| m.as_str());
            let mut name = wire_body::joined(above.chain(own.as_deref()));
            if name.is_empty() {
                "body".clone_into(&mut name);
            }
            let leaf = match &n.value {
                NodeValue::Leaf(leaf) if leaf.kind == LeafKind::File => {
                    // Only a multipart body holds a file's bytes; the others hold its name.
                    all.is_whole &= c.encoding != Encoding::Multipart;
                    all.fixed.push(name);
                    continue;
                }
                _ if is_unset(n) => {
                    all.unset.push(Field {
                        place: Place::Body(k),
                        part: "body",
                        name,
                        value: Some("null".to_owned()),
                        from: "not set in this request, and in another".to_owned(),
                        depth: n.depth.saturating_sub(1),
                        kind: "not set",
                        ..Field::default()
                    });
                    continue;
                }
                NodeValue::Leaf(leaf) => leaf,
                NodeValue::Bytes(spans) if text_of(n, spans).is_some() => {
                    let unknowns = || spans.iter().filter_map(|of| of.unknown.as_ref());
                    let from = unknowns().next().map(|_| Unknown::of(unknowns()));
                    let (reads, is_read) = again::reads(unknowns(), spans.len());
                    all.fields.push(Field {
                        reads,
                        is_read,
                        place: Place::Body(k),
                        part: "body",
                        name,
                        value: text_of(n, spans),
                        from: from.map_or(fixed.to_owned(), |of| plain_words::unknown(&of, origin)),
                        attacker: unknowns().find_map(|of| plain_words::attackers(of, origin)),
                        depth: n.depth.saturating_sub(1),
                        kind: "text",
                        ..Field::default()
                    });
                    continue;
                }
                NodeValue::Bytes(spans) => {
                    all.is_whole &= spans.iter().all(|s| s.bytes.is_some());
                    all.fixed.push(name);
                    continue;
                }
                NodeValue::Object(0) if n.is_open => {
                    all.fields.push(Field {
                        place: Place::Body(k),
                        part: "body",
                        name,
                        value: Some("{}".to_owned()),
                        from: plain_words::OPEN.to_owned(),
                        is_made: true,
                        is_open: true,
                        depth: n.depth.saturating_sub(1),
                        kind: "JSON",
                        ..Field::default()
                    });
                    continue;
                }
                _ => {
                    all.more.extend(n.is_open.then_some(name));
                    path.push((n.depth, own.unwrap_or_default()));
                    continue;
                }
            };
            let (from, attacker) = origin_of(&leaf.spans, origin, fixed);
            let (reads, is_read) = read_from(&leaf.spans);
            all.fields.push(Field {
                reads,
                is_read,
                place: Place::Body(k),
                part: "body",
                name,
                value: known(&leaf.spans),
                from: match is_open(leaf) {
                    true => format!("{from}; {}", plain_words::OPEN),
                    false => plain_words::from_and_why(from, &leaf.spans),
                },
                attacker,
                is_made: is_made(&leaf.spans),
                is_open: is_open(leaf),
                depth: n.depth.saturating_sub(1),
                kind: kind_word(leaf),
                ..Field::default()
            });
        }
    }
    all
}

/// The parts of the address and of the body of a record, for a row that names them, and what else the body holds.
pub fn parts_of(row: &ApiRow) -> (Vec<Field>, Vec<String>) {
    let Leaves { fields, fixed, .. } = leaves(row.body.as_ref(), &row.partition, FIXED);
    (
        address_fields(row).into_iter().chain(fields).collect(),
        fixed,
    )
}

/// The same of what the page sent.
pub fn parts_sent(o: &ObservedRequest) -> (Vec<Field>, Vec<String>) {
    let Leaves { fields, fixed, .. } = leaves(o.body.as_ref(), "", SENT);
    (sent_params(o).into_iter().chain(fields).collect(), fixed)
}

/// The unknowns of a record's path, and the params of its query.
fn address_fields(row: &ApiRow) -> Vec<Field> {
    let origin = row.partition.as_str();
    let mut fields = Vec::new();
    // Each unknown of the path is called as the request's text calls it.
    let mut called = RequestText::new(row).address_values.into_iter();
    for (k, of) in row.address.iter().enumerate() {
        let Some(unknown) = &of.unknown else {
            continue;
        };
        let (name, _, mark) = called.next().expect("the text names each unknown");
        let (reads, is_read) = read_from(std::slice::from_ref(of));
        fields.push(Field {
            reads,
            is_read,
            place: Place::Path(k),
            part: "path",
            name,
            value: of.value().map(str::to_owned),
            from: plain_words::from_and_why(
                plain_words::unknown(unknown, origin),
                std::slice::from_ref(of),
            ),
            attacker: plain_words::attackers(unknown, origin),
            is_made: is_made(std::slice::from_ref(of)),
            is_optional: mark == Mark::LeftOut,
            is_left_out: mark == Mark::LeftOut,
            ..Field::default()
        });
    }
    for (k, p) in row.params.iter().enumerate() {
        let from = p.unknown.as_ref().map(|u| {
            let from = plain_words::unknown(u, origin);
            plain_words::with_why(from, p.stands.as_ref())
        });
        let first = p.examples.first().map(|e| plain_words::decoded(&e.text));
        let (reads, is_read) = again::reads(p.unknown.iter(), 1);
        fields.push(Field {
            reads,
            is_read,
            place: Place::Param(k),
            part: "query",
            name: plain_words::decoded(&p.name),
            value: p
                .stands
                .as_ref()
                .map(|of| plain_words::decoded(&of.text))
                .or(first),
            from: from.unwrap_or_else(|| FIXED.to_owned()),
            is_made: p.stands.as_ref().is_some_and(stands_for_none),
            is_optional: p.is_optional,
            is_left_out: p.is_optional && p.stands.is_some(),
            attacker: p
                .unknown
                .as_ref()
                .and_then(|of| plain_words::attackers(of, origin)),
            ..Field::default()
        });
    }
    fields
}

/// The params of what the page sent, by the last value of each.
fn sent_params(o: &ObservedRequest) -> Vec<Field> {
    let of = |(k, p): (usize, &Param)| {
        let sent = p.examples.first().map(|e| plain_words::decoded(&e.text));
        Field {
            place: Place::Param(k),
            part: match p.location {
                Location::Path => "path",
                Location::Query => "query",
            },
            name: plain_words::decoded(&p.name),
            value: Some(sent.expect("a sent param has its value")),
            from: SENT.to_owned(),
            ..Field::default()
        }
    };
    o.params.iter().enumerate().map(of).collect()
}

/// A value that a person may choose for a field, and the place of the endpoint's request that has it.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Offered {
    text: String,
    known: Known,
    member: Option<usize>,
}

impl Field {
    fn offered(&self, k: usize) -> Option<Choices> {
        let choices = self.choices.iter().enumerate().map(|(o, of)| Choice {
            text: of.text.clone(),
            known: of.known,
            is_shown: self.value.as_ref() == Some(&of.text),
            act: Some(Act::Form(LineAct::Use(k, o))),
        });
        Choices::of(choices.collect(), self.how, Vec::new())
    }

    /// The person wrote this there. Whether that is another value; a field that held none and was left empty still holds none.
    fn types(&mut self, text: String) -> bool {
        let is_other = self.value.as_deref().unwrap_or_default() != text;
        if is_other {
            self.value = Some(text);
            TYPED.clone_into(&mut self.from);
            (self.is_made, self.is_open, self.is_set) = (false, false, true);
        }
        is_other
    }
}

impl SendForm {
    /// The form of `row`, or None where its request cannot be composed: a body that holds a file, whose bytes no record
    /// keeps, a buffer with a part nobody wrote, or bytes whose base64 the engine did not spell.
    pub fn new(row: &ApiRow) -> Option<SendForm> {
        let origin = row.partition.as_str();
        let mut fields = Vec::new();
        if let Some(unknown) = &row.method.unknown {
            let sent = row.sent_here.method.clone();
            let (reads, is_read) = read_from(std::slice::from_ref(&row.method));
            fields.push(Field {
                reads,
                is_read,
                place: Place::Method,
                part: "method",
                name: "method".to_owned(),
                from: seen_here(plain_words::unknown(unknown, origin), sent.is_some()),
                value: sent.or_else(|| row.method.text.clone()),
                attacker: plain_words::attackers(unknown, origin),
                ..Field::default()
            });
        }
        fields.extend(address_fields(row));
        for (k, h) in row.headers.iter().enumerate() {
            let own = |(n, _): &&(String, String)| n.eq_ignore_ascii_case(&h.name);
            let sent = row.sent_here.headers.iter().find(own).map(|(_, v)| v);
            let value = known(&h.value).filter(|_| !is_made(&h.value));
            let sent = sent.filter(|v| value.is_none() && fits(&h.value, v));
            let (from, _) = origin_of(&h.value, origin, FIXED);
            let mut from = match sent {
                Some(_) => from,
                None => plain_words::from_and_why(from, &h.value),
            };
            if let [first, _, ..] = &h.value[..]
                && let (Some(t), None) = (&first.text, &first.unknown)
            {
                from = format!("begins with `{}`, then {from}", t.trim_end());
            }
            let (reads, is_read) = read_from(&h.value);
            fields.push(Field {
                reads,
                is_read,
                place: Place::Header(k),
                part: "header",
                name: h.name.clone(),
                from: seen_here(from, sent.is_some()),
                is_made: sent.is_none() && is_made(&h.value),
                value: value.or_else(|| sent.cloned()).or_else(|| known(&h.value)),
                ..Field::default()
            });
        }
        let body = leaves(row.body.as_ref(), origin, FIXED);
        fields.extend(body.is_whole.then_some(body.fields)?);
        fields.extend(SendForm::others(row, &fields));
        Some(SendForm {
            request: Request::Recorded(Box::new(row.clone())),
            fields,
            more: body.more,
            unset: body.unset,
        })
    }

    /// The form of a request the person's page sent by `method`, each field the value it last sent; None as for a record.
    pub fn sent(method: &str, o: &ObservedRequest) -> Option<SendForm> {
        let mut fields = sent_params(o);
        fields.retain(|field| field.part == "query");
        for (k, (name, value)) in o.headers.iter().enumerate() {
            fields.push(Field {
                place: Place::Header(k),
                part: "header",
                name: name.clone(),
                value: Some(value.clone()),
                from: SENT.to_owned(),
                ..Field::default()
            });
        }
        let body = leaves(o.body.as_ref(), "", SENT);
        fields.extend(body.is_whole.then_some(body.fields)?);
        Some(SendForm {
            request: Request::Sent {
                method: method.to_owned(),
                request: Box::new(o.clone()),
            },
            fields,
            more: body.more,
            unset: body.unset,
        })
    }

    /// The names of the fields that hold no value yet.
    pub fn missing(&self) -> Vec<&str> {
        self.fields
            .iter()
            .filter(|f| f.value.is_none() && !f.is_left_out && f.place != Place::Read)
            .map(|f| f.name.as_str())
            .collect()
    }

    /// The request with every field's value in its place.
    fn edited(&self) -> Option<Request> {
        let mut request = self.request.clone();
        for f in self.fields.iter().filter(|f| f.place != Place::Read) {
            if f.is_left_out {
                leave_out(&mut request, f.place);
                continue;
            }
            let mut value = f.value.clone()?;
            let text = !matches!(f.place, Place::Header(_) | Place::Method);
            if self.request.form_submitted() && text {
                value = form_newlines(&value);
            }
            match f.place {
                Place::Param(k) => fill_param(&mut request, k, value),
                Place::Path(k) => {
                    let Request::Recorded(a) = &mut request else {
                        unreachable!("the page sent its request to a known address")
                    };
                    a.address[k] = Span::own(value);
                }
                Place::Method => {
                    let Request::Recorded(a) = &mut request else {
                        unreachable!("the page sent its request by a known method")
                    };
                    a.method = Span::own(value.trim().to_uppercase());
                }
                Place::Header(k) => request.set_header(k, value),
                Place::Read => unreachable!("it is no part of the request"),
                Place::Body(k) => {
                    let Some(BodyContent::Composed(c)) = request.body_mut().map(|b| &mut b.content)
                    else {
                        unreachable!(
                            "a field of a body's node stands in a record with no structure"
                        )
                    };
                    let node = &mut c.nodes[k];
                    let of = &mut node.value;
                    if let NodeValue::Bytes(spans) = of {
                        let bytes = value.clone().into_bytes();
                        *spans = vec![ByteSpan {
                            length: bytes.len() as u64,
                            bytes: Some(bytes),
                            unknown: None,
                            domain: Domain::default(),
                        }];
                        node.may_be_text = Some(value);
                        continue;
                    }
                    if matches!(of, NodeValue::Object(0)) {
                        *of = NodeValue::Leaf(Box::new(Leaf {
                            kind: LeafKind::Json,
                            example_kind: None,
                            spans: Vec::new(),
                            domain: Domain::default(),
                            others: Vec::new(),
                        }));
                    }
                    let NodeValue::Leaf(leaf) = of else {
                        unreachable!("a body field stands on a node that is no leaf")
                    };
                    fill_leaf(leaf, value);
                }
            }
        }
        // A number no record holds, or bytes no message is, cannot be sent.
        let unsent = |b: &Body| match &b.content {
            BodyContent::Composed(c) => {
                let wire = [Encoding::Protobuf, Encoding::Grpc, Encoding::GrpcText];
                wire.contains(&c.encoding) && wire_body::encode(c).is_none()
            }
            BodyContent::Sent(_) => false,
        };
        (!request.body_mut().is_some_and(|b| unsent(b))).then_some(request)
    }

    /// The request the fields state, or None while one of them holds no value, or one its place in the body cannot hold.
    pub fn filled(&self) -> Option<Filled> {
        let r = self.edited()?.text();
        debug_assert!(
            r.inputs.is_empty(),
            "a form with a value in every field still states a placeholder"
        );
        Some(Filled {
            method: r.method,
            address: r.address,
            headers: r.headers.into_iter().map(|(n, v, _)| (n, v)).collect(),
            body: r.body.map(|b| match b {
                Payload::Text(t) => t.into_bytes(),
                Payload::Bytes(b) => b,
            }),
        })
    }
}

/// Has the request be one of which the page has none for the parameter.
fn leave_out(request: &mut Request, of: Place) {
    let Request::Recorded(a) = request else {
        unreachable!("the page sent what stands there")
    };
    match of {
        Place::Path(k) => a.address[k].text = None,
        Place::Param(k) => {
            let of = &mut a.params[k];
            of.stands.get_or_insert_with(|| Stands {
                text: String::new(),
                why: Why::Made,
            });
        }
        _ => unreachable!("only a parameter of the query is left out"),
    }
}

/// The value as it is written in a query: as the page wrote it where it is one of the page's own, and else each byte that has a meaning there
/// escaped.
fn written(p: &Param, value: String) -> String {
    let stands = p.stands.iter().map(|of| &of.text);
    let mut own = p.examples.iter().map(|e| &e.text).chain(stands);
    let own = own.find(|own| plain_words::decoded(own) == value);
    own.cloned().unwrap_or_else(|| {
        let mut out = String::new();
        percent::encode_all(&value, percent::FORM, &mut out);
        out
    })
}

fn fill_param(request: &mut Request, k: usize, value: String) {
    let row = match request {
        Request::Recorded(a) => a,
        Request::Sent { request, .. } => {
            let p = &mut request.params[k];
            p.examples[0].text = written(p, value);
            return;
        }
    };
    let p: &mut Param = &mut row.params[k];
    let value = written(p, value);
    (p.unknown, p.stands) = (None, None);
    p.examples = vec![Example {
        text: value,
        provenance: row.provenance,
    }];
}

fn fill_leaf(leaf: &mut Leaf, value: String) {
    // One that nobody changed is of the kind that it was recorded with.
    let is_same = known(&leaf.spans).as_ref() == Some(&value);
    let own = leaf
        .example_kind
        .filter(|_| leaf.kind == LeafKind::Unknown && is_same);
    let (kind, value) = match own.unwrap_or(leaf.kind) {
        kind @ (LeafKind::String | LeafKind::File) => (kind, value),
        _ => typed_kind(value),
    };
    leaf.kind = kind;
    leaf.spans = vec![Span::own(value)];
}

/// What a line of the form does when the person clicks it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineAct {
    /// Field `0` edited.
    Edit(usize),
    /// Field `0` given the value `1` of those that it has elsewhere.
    Use(usize, usize),
    /// Field `0`, which holds nothing yet, given the empty text.
    Empty(usize),
    /// Field `0`, which the page may leave out, left out or put in again.
    LeaveOut(usize),
    /// The request spoken by the document at `0` of the ones it can speak as.
    Speaker(usize),
    /// The cookies sent, or not.
    Cookies,
    /// The redirect the send stopped at followed.
    Follow,
    /// The form of the request that the page asked for in the place of this one.
    TakesOther,
    /// The form of the request whose reply the page waits for.
    OpensNeeded,
    /// The form of the request at `0` of those whose replies this one has values of.
    OpensReply(usize),
    /// Back to the request that waited for this reply, which the page makes again with it.
    Returns,
}

/// Where the person goes from a form.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goes {
    /// To the form of this request.
    To(Identity),
    Back,
    /// To that of the endpoint's request at this place, which has the value that the person chose for this field.
    Chosen(usize, usize),
}

/// A send's reply, as the zone read it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Reply {
    pub status: u16,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// Where the form's request stands.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Sent {
    /// Nothing was sent; the text says why the last click sent nothing, or is empty.
    No(String),
    /// The person is asked to confirm it.
    Asked,
    /// It left, by the number the session gave it.
    Out(u64),
    Replied(Reply),
    /// It was answered with a redirect to `target`, which a browser would have `followed`.
    Redirected {
        reply: Reply,
        target: String,
        followed: bool,
    },
    /// It ended with no reply.
    Failed(String),
}

/// The form as the person has it open.
#[derive(Clone, Debug)]
pub struct SendView {
    pub form: SendForm,
    /// The documents it can speak as, by the session's index, and which of them it does.
    pub speakers: Vec<usize>,
    pub speaker: usize,
    pub cookies: bool,
    /// The field being typed into.
    pub editing: Option<(usize, TextEdit)>,
    pub sent: Sent,
    /// Whether the person asked to follow the redirect it stopped at.
    pub follow: bool,
    /// The site that the record is of.
    partition: String,
    again: Again,
    /// Whether the person set something that the page reads since its code made the request.
    is_set_anew: bool,
    /// What the page's code is to stop with.
    stops: Option<(MadeBy, u32)>,
    pub goes: Option<Goes>,
    /// The request that waits for the reply to this one.
    waiting: Option<String>,
    /// Those whose replies this one has values of that the person sent since.
    renewed: Vec<Identity>,
}

impl SendView {
    pub fn new(form: SendForm, speakers: Vec<usize>) -> SendView {
        SendView {
            form,
            speakers,
            speaker: 0,
            cookies: false,
            editing: None,
            sent: Sent::No(String::new()),
            follow: false,
            partition: String::new(),
            again: Again::Idle,
            is_set_anew: false,
            stops: None,
            goes: None,
            waiting: None,
            renewed: Vec::new(),
        }
    }

    /// The form of a record of this site.
    pub fn of(self, partition: &str) -> SendView {
        SendView {
            partition: partition.to_owned(),
            ..self
        }
    }

    /// The request the form states, spoken by its document of `speakers`, and the partition it goes in. Err says what it
    /// lacks.
    pub fn request(&mut self, speakers: &[Speaker]) -> Result<(FetchRequest, Site), String> {
        self.commit();
        let Some(&s) = self.speakers.get(self.speaker) else {
            return Err("no document of this record is known to speak as".to_owned());
        };
        let Some(filled) = self.form.filled() else {
            return Err(format!("fill in {}", self.form.missing().join(", ")));
        };
        let s = &speakers[s];
        Ok((
            person_send::request(&filled, s, self.cookies)?,
            s.top_level_site.clone(),
        ))
    }

    /// The typed text becomes its field's value; a field that held none and was left empty still holds none.
    pub fn commit(&mut self) {
        let Some((k, e)) = self.editing.take() else {
            return;
        };
        if self.form.fields[k].types(e.text) {
            self.sets(k);
        }
    }

    /// The field has another value by the person.
    fn sets(&mut self, k: usize) {
        self.form.sets_all(k);
        self.is_set_anew |= self.form.fields[k].is_read;
        self.changed();
    }

    /// The request is another one now: why the last was not sent no longer holds, and a reply stands until the next send
    /// has its own.
    fn changed(&mut self) {
        if matches!(self.sent, Sent::No(_)) {
            self.sent = Sent::No(String::new());
        }
    }

    /// The person's press of `k` while a field is typed into: Enter and Tab keep the text, Tab goes on to the next field,
    /// and Escape drops it.
    pub fn key(&mut self, k: &Key) {
        let Some((at, e)) = &mut self.editing else {
            return;
        };
        if e.key(k) {
            return;
        }
        let at = *at;
        match k.key.as_str() {
            "Escape" => self.editing = None,
            "Enter" => self.commit(),
            "Tab" => {
                self.commit();
                let n = self.form.fields.len();
                self.edit(
                    if k.modifiers.shift {
                        at + n - 1
                    } else {
                        at + 1
                    } % n,
                );
            }
            _ => {}
        }
    }

    /// The field has a value that no request of the endpoint has. Where the page's code makes the request, it makes it again with that.
    fn chooses(&mut self, k: usize, text: String) {
        let f = &mut self.form.fields[k];
        f.value = Some(text);
        CHOSEN.clone_into(&mut f.from);
        (f.is_made, f.is_open, f.is_set) = (false, false, true);
        let is_read = f.is_read;
        self.sets(k);
        if is_read && matches!(self.composes(), Some((_, true))) {
            self.presses_compose();
        }
    }

    /// The form with the values that its endpoint's fields have. `done`: the pages whose solvers have run what they can reach.
    pub fn offers(mut self, all: &[FieldValues], done: &HashSet<u64>) -> SendView {
        for field in std::mem::take(&mut self.form.unset) {
            let is_set = |of: &FieldValues| {
                let has_value = of.values.iter().any(|of| of.text != "null");
                has_value && (of.way.part, &of.name) == (field.part, &field.name)
            };
            if all.iter().any(is_set) {
                let is_behind = |of: &Field| match (of.place, field.place) {
                    (Place::Body(of), Place::Body(own)) => of > own,
                    (of, _) => of == Place::Read,
                };
                let fields = &mut self.form.fields;
                let at = fields.iter().position(is_behind).unwrap_or(fields.len());
                fields.insert(at, field);
            }
        }
        for field in &mut self.form.fields {
            let is_its = |of: &&FieldValues| (of.way.part, &of.name) == (field.part, &field.name);
            let Some(of) = all.iter().find(is_its) else {
                continue;
            };
            field.how = of.how(done);
            let values = of.values.iter().map(|of| Offered {
                text: of.text.clone(),
                known: of.known,
                member: of.member,
            });
            field.choices = values.collect();
        }
        self
    }

    /// The person chose this for the field of that name before the form was there.
    pub fn starts_with(&mut self, (part, name): (&str, &str), text: &str) {
        let mut fields = self.form.fields.iter();
        if let Some(k) = fields.position(|of| (of.part, &of.name[..]) == (part, name)) {
            self.chooses(k, text.to_owned());
        }
    }

    /// The form of another request of the endpoint takes the place of `old`, whose field `chosen` the person gave the value that this one has: what
    /// they set in the others stays theirs.
    pub fn follows(mut self, old: &SendView, chosen: usize) -> SendView {
        for (k, field) in old.form.fields.iter().enumerate() {
            let mut own = self.form.fields.iter();
            let is_it = |of: &Field| (of.part, &of.name) == (field.part, &field.name);
            let at = own.position(is_it).filter(|_| field.is_set && k != chosen);
            if let Some((at, text)) = at.zip(field.value.clone())
                && self.form.fields[at].types(text)
            {
                self.sets(at);
            }
        }
        (self.speaker, self.cookies) =
            (old.speaker.min(self.speakers.len().max(1) - 1), old.cookies);
        self
    }

    fn edit(&mut self, k: usize) {
        let held = self.form.fields[k].value.as_deref().unwrap_or_default();
        self.editing = Some((k, TextEdit::of(held)));
    }

    /// The person's click on a line that does `act`.
    pub fn act(&mut self, act: LineAct) {
        match act {
            LineAct::Edit(k) if self.editing.as_ref().is_some_and(|(at, _)| *at == k) => return,
            LineAct::Edit(k) => {
                self.commit();
                self.form.fields[k].is_left_out = false;
                self.edit(k);
                return;
            }
            LineAct::Use(k, other) => {
                self.commit();
                let f = &mut self.form.fields[k];
                let Offered { text, member, .. } = f.choices[other].clone();
                if f.value.as_ref() == Some(&text) {
                    return;
                }
                if let Some(member) = member {
                    self.goes = Some(Goes::Chosen(member, k));
                    return;
                }
                return self.chooses(k, text);
            }
            LineAct::Empty(k) => {
                self.commit();
                let f = &mut self.form.fields[k];
                f.value.get_or_insert_default();
                TYPED.clone_into(&mut f.from);
                f.is_set = true;
                return self.sets(k);
            }
            LineAct::LeaveOut(k) => {
                self.commit();
                self.form.fields[k].is_left_out = true;
            }
            LineAct::Speaker(k) => self.speaker = k,
            LineAct::Follow => {
                self.follow = true;
                return;
            }
            LineAct::Cookies => self.cookies = !self.cookies,
            LineAct::TakesOther => return self.takes_other(),
            LineAct::OpensNeeded => {
                self.goes = self.needs().map(Goes::To);
                return;
            }
            LineAct::OpensReply(k) => {
                self.goes = self.rests_on().get(k).map(|(_, of)| Goes::To(of.row));
                return;
            }
            LineAct::Returns => {
                self.goes = Some(Goes::Back);
                return;
            }
        }
        self.changed();
    }

    /// The form's lines, its documents by their indices in `speakers`.
    pub fn lines(&self, l: &mut Lines, speakers: &[Speaker]) {
        self.outcome(l);
        self.again_lines(l);
        l.heading("Send this request");
        if self.speakers.is_empty() {
            l.field("speaks as", "no document of this record is known");
        }
        for (k, &s) in self.speakers.iter().enumerate() {
            let s = &speakers[s];
            let url = stripped(s.record.url());
            let (label, tone, act) = if k == self.speaker {
                ("speaks as", Tone::Plain, None)
            } else {
                ("or as", Tone::Link, Some(LineAct::Speaker(k)))
            };
            l.acting(label, url, tone, act);
            let mut place = s.place.clone();
            if s.top_level_site != Site::of_origin(s.record.origin()) {
                place += &format!(", under {}", s.top_level_site);
            }
            if !url.starts_with("http") {
                place += ", which sends no Referer";
            }
            l.field("", &place);
        }
        let cookies = if self.cookies {
            "sent, as this document would send them"
        } else {
            "not sent"
        };
        l.acting("cookies", cookies, Tone::Link, Some(LineAct::Cookies));
        if self.composes().is_some() {
            l.field("Compose", COMPOSES);
            self.replies(l);
        }
        let mut part = "";
        for (k, f) in self.form.fields.iter().enumerate() {
            if f.part != part {
                part = f.part;
                l.heading(match part {
                    "method" => "Method",
                    "path" => "In the path",
                    "query" => "In the query",
                    "header" => "Headers",
                    "read" => "What else the page makes it of",
                    _ => "Body",
                });
            }
            let part = Piece {
                depth: 0,
                kind: f.kind,
                from: f.from.clone(),
            };
            let (value, tone) = match (&self.editing, &f.value) {
                (Some((at, e)), _) if *at == k => {
                    let (before, after) = e.halves();
                    (format!("{before}\u{2502}{after}"), Tone::Editing)
                }
                _ if f.is_left_out => (
                    format!("{}: press to add it", plain_words::LEFT_OUT),
                    Tone::Unknown,
                ),
                (_, Some(value)) if f.is_made => (value.clone(), Tone::Made),
                (_, Some(value)) => (value.clone(), Tone::Input),
                (_, None) if f.place == Place::Read => ("as it was".to_owned(), Tone::Input),
                (_, None) => ("fill in".to_owned(), Tone::Unknown),
            };
            l.part((&f.name, &value), tone, Some(LineAct::Edit(k)), part);
            l.offers(f.offered(k));
            if f.value.is_none() && !f.is_left_out && f.place != Place::Read {
                l.acting(
                    "  or use",
                    "an empty text",
                    Tone::Link,
                    Some(LineAct::Empty(k)),
                );
            }
            if f.is_optional && !f.is_left_out {
                l.acting(
                    "  or",
                    "leave it out",
                    Tone::Link,
                    Some(LineAct::LeaveOut(k)),
                );
            }
        }
        for of in &self.form.more {
            let name = if of == "body" { "" } else { of };
            let part = Piece::default();
            l.part((name, plain_words::MORE), Tone::Unknown, None, part);
        }
        let form = self.as_typed();
        if let Some(r) = form.filled() {
            l.heading("What it says");
            l.field(&r.method, &r.address);
            if let Some(b) = &r.body {
                body_lines(l, b);
            }
        }
    }

    /// The form with what is being typed in its place.
    fn as_typed(&self) -> SendForm {
        let mut form = self.form.clone();
        if let Some((k, e)) = &self.editing {
            form.fields[*k].types(e.text.clone());
        }
        form
    }

    /// What is wrong with the request as it is, which the person may send all the same.
    pub fn warning(&self) -> Option<String> {
        let is_no_json = || self.is_no_json().map(str::to_owned);
        self.is_uneven().or_else(is_no_json)
    }

    fn is_no_json(&self) -> Option<&'static str> {
        let filled = self.as_typed().filled()?;
        let is_json = |(name, value): &(String, String)| {
            let kind = mime_sniff::MimeType::parse(value).map(|kind| kind.essence());
            name.eq_ignore_ascii_case("content-type") && kind.as_deref() == Some("application/json")
        };
        let body = std::str::from_utf8(filled.body.as_deref()?).ok()?;
        (filled.headers.iter().any(is_json) && json(body).is_none())
            .then_some("The body is not JSON, though the request says that it is.")
    }

    fn outcome(&self, l: &mut Lines) {
        match &self.sent {
            Sent::No(why) if why.is_empty() => {}
            Sent::No(why) => {
                l.heading("Not sent");
                l.field("", why);
            }
            Sent::Asked => {
                l.heading("Waiting for your answer");
                l.field("", "the window asks whether to send it");
            }
            Sent::Out(_) => l.heading("Sent, waiting for the reply"),
            Sent::Failed(why) => {
                l.heading("The last send got no reply");
                l.field("", why);
            }
            Sent::Redirected {
                reply,
                target,
                followed,
            } => {
                reply_head(l, reply);
                l.heading("It redirects");
                l.field("to", target);
                if *followed {
                    l.acting(
                        "",
                        "Follow it: another request, shown to you first",
                        Tone::Link,
                        Some(LineAct::Follow),
                    );
                } else {
                    l.field("", "an address no browser follows a redirect to");
                }
            }
            Sent::Replied(r) => {
                reply_head(l, r);
                if let Some(waiting) = &self.waiting {
                    l.field("waits for it", waiting);
                    l.acting(
                        "",
                        "make that one with it",
                        Tone::Link,
                        Some(LineAct::Returns),
                    );
                }
                l.heading(&format!("Reply body, {} bytes", r.body.len()));
                body_lines(l, &r.body);
            }
        }
    }
}

fn reply_head(l: &mut Lines, r: &Reply) {
    l.heading(&format!("The last send's reply, {}", r.status));
    l.field("from", &r.url);
    for (n, v) in &r.headers {
        l.field(n, v);
    }
}

/// `t` with each member and element of the JSON it is on a line of its own, its tokens untouched, or `t` where it is none.
fn indented(t: &str) -> std::borrow::Cow<'_, str> {
    if json(t).is_none() {
        return t.into();
    }
    let (mut out, mut depth, mut quoted, mut escaped) = (String::new(), 0usize, false, false);
    let line = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n("  ", depth));
    };
    for c in t.chars() {
        if quoted {
            out.push(c);
            quoted = escaped || c != '"';
            escaped = !escaped && c == '\\';
            continue;
        }
        match c {
            ' ' | '\t' | '\r' | '\n' => {}
            '{' | '[' => {
                out.push(c);
                depth += 1;
                line(&mut out, depth);
            }
            '}' | ']' => {
                depth -= 1;
                if out.trim_end().ends_with(if c == '}' { '{' } else { '[' }) {
                    out.truncate(out.trim_end().len());
                } else {
                    line(&mut out, depth);
                }
                out.push(c);
            }
            ',' => {
                out.push(c);
                line(&mut out, depth);
            }
            ':' => out.push_str(": "),
            _ => {
                quoted = c == '"';
                out.push(c);
            }
        }
    }
    out.into()
}

/// Bytes as the lines of their text, or as what they are where they are none.
fn body_lines(l: &mut Lines, bytes: &[u8]) {
    match std::str::from_utf8(bytes) {
        Ok(t) => {
            for line in indented(t).lines() {
                l.acting("", line, Tone::Plain, None);
            }
        }
        Err(_) => l.field("", "bytes that are no text"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field_values::{self, Leaves};
    use crate::record_detail::tests_unknown;
    use apiclient_view::body::{Composed, Name, Wire, WireKind};
    use apiclient_view::endpoint::{Outcome, RequestKind};
    use apiclient_view::identity::Kind as RowKind;
    use apiclient_view::surface::{Header, Provenance, RequestOf};
    use apiclient_view::unknown::Stands;
    use std::collections::HashMap;

    /// `POST https://a.test/api/users/{id}?tab=a` with the body `{"role": <unknown>, "page": 1}`.
    fn record() -> ApiRow {
        let mut a = crate::record_detail::tests_row();
        a.method = Span::own("POST");
        a.address.truncate(2);
        a.params = vec![Param {
            name: "tab".to_owned(),
            location: Location::Query,
            unknown: None,
            examples: vec!["a", "b"]
                .into_iter()
                .map(|t| Example {
                    text: t.to_owned(),
                    provenance: a.provenance,
                })
                .collect(),
            stands: None,
            is_optional: false,
            domain: Default::default(),
        }];
        let node = |depth, name: Option<&str>, value| Node {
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
        };
        let leaf = |kind, text: Option<&str>, from: Option<&str>| {
            NodeValue::Leaf(Box::new(Leaf {
                kind,
                example_kind: None,
                spans: vec![Span {
                    text: text.map(str::to_owned),
                    unknown: from.map(|from| tests_unknown(false, from, &["role"])),
                    ..Span::default()
                }],
                domain: Default::default(),
                others: Vec::new(),
            }))
        };
        a.body = Some(Body {
            mime: Some("application/json".to_owned()),
            content: BodyContent::Composed(Composed {
                encoding: Encoding::Json,
                nodes: vec![
                    node(0, None, NodeValue::Object(2)),
                    node(
                        1,
                        Some("role"),
                        leaf(
                            LeafKind::Unknown,
                            None,
                            Some("reply 1 to GET https://a.test/cfg"),
                        ),
                    ),
                    node(1, Some("page"), leaf(LeafKind::Number, Some("1"), None)),
                ],
            }),
        });
        a
    }

    fn typed(v: &mut SendView, field: usize, text: &str) {
        v.act(LineAct::Edit(field));
        v.editing = Some((field, TextEdit::of(text)));
        v.commit();
    }

    /// A field no run saw a value of starts empty and keeps the request from being stated; a filled one stands in its
    /// place, a text as a JSON string and a number as a number, and no field changes the others.
    #[test]
    fn a_form_states_its_request_once_filled() {
        let mut v = SendView::new(SendForm::new(&record()).expect("a form"), vec![]);
        let names: Vec<&str> = v.form.fields.iter().map(|f| &f.name[..]).collect();
        assert_eq!(names, ["id", "tab", "role", "page"]);
        assert_eq!(v.form.missing(), ["role"]);
        typed(&mut v, 2, "");
        assert!(
            v.form.filled().is_none(),
            "a field passed through is not filled"
        );
        typed(&mut v, 2, "ad\"min");
        let r = v.form.filled().expect("every field holds a value");
        assert_eq!(r.address, "https://a.test/api/users/42?tab=a");
        assert_eq!(
            r.body.as_deref(),
            Some(&br#"{"role":"ad\"min","page":1}"#[..])
        );
        typed(&mut v, 2, "\"3\"");
        let r = v.form.filled().expect("every field holds a value");
        assert!(r.body.expect("a body").starts_with(br#"{"role":"3""#));
        typed(&mut v, 2, "3");
        typed(&mut v, 0, "7");
        let mut named = record();
        named.written = ["a", "b"].map(str::to_owned).to_vec();
        let values = field_values::joined(&[(0, &Leaves::recorded(&named))]);
        v = v.offers(&values, &HashSet::new());
        v.act(LineAct::Use(1, 1));
        let r = v.form.filled().expect("every field holds a value");
        assert_eq!(r.address, "https://a.test/api/users/7?tab=b");
        assert!(r.body.expect("a body").starts_with(br#"{"role":3"#));
    }

    /// What stands for a value that is not known is sent as it is, of its kind, until the person writes another; the form says of each value
    /// whose it is, and the person's own is no longer the page's.
    /// The parameter is computed of what the role is, and of a key that nothing of the request shows.
    #[test]
    fn what_the_page_reads_is_set_and_what_it_computes_is_made_again() {
        use apiclient_messages::records::Kind;
        use apiclient_view::unknown::How;
        let computed = |text: &str| {
            let mut a = record();
            a.made = Some(MadeBy {
                page: 1,
                document: 2,
                record: 3,
            });
            let role = tests_unknown(false, "reply 1 to GET https://a.test/cfg", &["role"]);
            let key = tests_unknown(false, "reply 1 to GET https://a.test/cfg", &["key"]);
            let mut of = Unknown::of([&role, &key]);
            of.reads.iter_mut().for_each(|read| read.how = How::Made);
            a.params[0].unknown = Some(of);
            a.params[0].examples.truncate(1);
            a.params[0].examples[0].text = text.to_owned();
            a
        };
        let mut v = SendView::new(SendForm::new(&computed("a")).expect("a form"), vec![]);
        let names: Vec<&str> = v.form.fields.iter().map(|f| &f.name[..]).collect();
        assert_eq!(names, ["id", "tab", "role", "page", "key"]);
        assert_eq!(v.composes(), Some(("Compose", false)));
        typed(&mut v, 2, "admin");
        assert_eq!(v.composes(), Some(("Compose", true)));
        let said = v.warning().expect("the parameter is the old one");
        assert!(
            said.starts_with("The page computes tab from role: "),
            "{said}"
        );
        v.presses_compose();
        let Some(Asks::Composes(of, set, _)) = v.take_asks(&HashMap::new()) else {
            panic!("it asks for it");
        };
        assert_eq!((of.record, set.len()), (3, 1));
        assert_eq!(
            (&set[0].path[..], &set[0].text[..]),
            (&["role".to_owned()][..], "admin")
        );
        assert_eq!(set[0].kind, Kind::Text);
        v.runs(Some(7));
        assert_eq!(v.composes(), Some(("Stop", true)));
        let same = |a: ApiRow| crate::solving::Composed::Same(Box::new(a), Vec::new());
        assert!(!v.came(6, same(computed("b"))), "it is another one's");
        let mut new = computed("b");
        let Some(BodyContent::Composed(c)) = new.body.as_mut().map(|b| &mut b.content) else {
            unreachable!("record() has a composed body");
        };
        let NodeValue::Leaf(leaf) = &mut c.nodes[1].value else {
            unreachable!("it is a leaf");
        };
        leaf.spans[0].text = Some("admin".to_owned());
        assert!(v.came(7, same(new)));
        assert_eq!(
            (v.composes(), v.warning()),
            (Some(("Compose", false)), None)
        );
        let filled = v.form.filled().expect("each has a value");
        assert_eq!(filled.address, "https://a.test/api/users/42?tab=b");
        assert_eq!(v.form.fields[2].from, TYPED);
        let mut l = Lines::default();
        v.lines(&mut l, &[]);
        assert_eq!(
            (&l.0[1].label[..], &l.0[1].value[..]),
            ("new with it", "tab")
        );
    }

    #[test]
    fn what_a_server_answered_since_goes_into_the_request_that_has_values_of_it() {
        let made = |record| MadeBy {
            page: 1,
            document: 2,
            record,
        };
        let token = ApiRow {
            made: Some(made(4)),
            identity: Identity {
                kind: RowKind::Endpoint,
                digest: 7,
            },
            ..record()
        };
        let of = RequestOf {
            record: 4,
            row: token.identity,
        };
        let pays = ApiRow {
            made: Some(made(5)),
            replies: vec![("reply 1 to GET https://a.test/token".to_owned(), of)],
            ..record()
        };
        let form = |of: &ApiRow| SendView::new(SendForm::new(of).expect("a form"), vec![]);
        let act = |v: &SendView, value: &str| {
            let mut l = Lines::default();
            v.lines(&mut l, &[]);
            let line = l.0.iter().find(|of| of.value.contains(value));
            let act = line.expect("the line is there").act;
            let Some(crate::record_detail::Act::Form(act)) = act else {
                panic!("it does something");
            };
            act
        };
        let mut v = form(&pays);
        let opens = act(&v, "a.test/token");
        v.act(opens);
        assert_eq!(v.goes, Some(Goes::To(token.identity)));
        let mut first = form(&token).waited_for(&v);
        let reply = Reply {
            status: 200,
            url: "https://a.test/token".to_owned(),
            headers: Vec::new(),
            body: b"{}".to_vec(),
        };
        first.sent = Sent::Replied(reply.clone());
        let returns = act(&first, "make that one with it");
        first.act(returns);
        assert_eq!(first.goes, Some(Goes::Back));
        let answers = HashMap::from([(token.identity, reply.clone())]);
        let mut v = v.answered(&answers);
        v.goes_on();
        let Some(Asks::Composes(_, _, renewed)) = v.take_asks(&answers) else {
            panic!("it is made again at once");
        };
        assert_eq!((renewed[0].record, &renewed[0].reply), (4, &reply));
    }

    #[test]
    fn what_stands_for_a_value_is_told_from_what_is_typed() {
        let mut a = record();
        let Some(BodyContent::Composed(c)) = a.body.as_mut().map(|b| &mut b.content) else {
            unreachable!("record() has a composed body");
        };
        let mut stands = |k: usize, kind, text: &str, why| {
            let NodeValue::Leaf(leaf) = &mut c.nodes[k].value else {
                unreachable!("they are leaves");
            };
            leaf.kind = LeafKind::Unknown;
            leaf.example_kind = Some(kind);
            leaf.spans[0].text = None;
            let of = leaf.spans[0].unknown.clone();
            leaf.spans[0].unknown = of.or(Some(tests_unknown(false, "window.name", &[])));
            leaf.spans[0].stands = Some(Stands {
                text: text.to_owned(),
                why,
            });
        };
        stands(1, LeafKind::String, "7", Why::Made);
        stands(2, LeafKind::Json, "[1]", Why::Asked);
        let mut v = SendView::new(SendForm::new(&a).expect("a form"), vec![]);
        let body = |v: &SendView| {
            let body = v.form.filled().expect("each has a value").body;
            String::from_utf8(body.expect("a body")).expect("text")
        };
        assert_eq!(body(&v), r#"{"role":"7","page":[1]}"#);
        assert!(v.form.fields[2].is_made && !v.form.fields[3].is_made);
        assert!(v.form.fields[2].from.ends_with("; made up, to be replaced"));
        v.act(LineAct::Edit(2));
        for text in ["a", "b"] {
            v.key(&Key {
                pressed: true,
                key: text.to_owned(),
                code: String::new(),
                location: 0,
                repeat: false,
                modifiers: Default::default(),
                key_code: 0,
                text: text.to_owned(),
                composes: None,
            });
        }
        assert_eq!(body(&v), r#"{"role":"7","page":[1]}"#);
        let says = |v: &SendView| {
            let mut l = Lines::default();
            v.lines(&mut l, &[]);
            l.0.iter().any(|line| line.value.contains("\"7ab\""))
        };
        assert!(says(&v), "what is typed is said before it is kept");
        v.commit();
        assert_eq!(v.form.fields[2].from, TYPED);
        assert!(!v.form.fields[2].is_made && says(&v));
    }

    /// A body that is stated as JSON and is none is told of.
    #[test]
    fn a_body_that_is_not_json_is_told_of() {
        let mut a = record();
        let Some(BodyContent::Composed(c)) = a.body.as_mut().map(|b| &mut b.content) else {
            unreachable!("record() has a composed body");
        };
        let NodeValue::Leaf(leaf) = c.nodes[2].value.clone() else {
            unreachable!("it is a leaf");
        };
        c.encoding = Encoding::Text;
        c.nodes.truncate(1);
        c.nodes[0].value = NodeValue::Leaf(Box::new(Leaf {
            kind: LeafKind::String,
            ..*leaf
        }));
        let mut v = SendView::new(SendForm::new(&a).expect("a form"), vec![]);
        assert_eq!(v.warning(), None);
        typed(&mut v, 2, "{\"a\":}");
        assert!(v.warning().is_some());
        typed(&mut v, 2, "{\"a\":1}");
        assert_eq!(v.warning(), None);
    }

    /// A method and a header no run saw a value of are fields, filled with what the page itself sends here where it does, and
    /// what is typed is sent as it is, braces and all.
    #[test]
    fn an_unknown_method_and_header_are_fields() {
        let mut a = record();
        a.body = None;
        let unknown = |source| Span {
            text: None,
            unknown: Some(tests_unknown(false, source, &[])),
            ..Span::default()
        };
        a.method = unknown("window.name");
        a.headers = vec![Header {
            name: "X-Id".to_owned(),
            value: vec![unknown("location.search")],
        }];
        let mut v = SendView::new(SendForm::new(&a).expect("a form"), vec![]);
        assert_eq!(v.form.missing(), ["method", "X-Id"]);
        typed(&mut v, 0, "patch");
        typed(&mut v, 3, "{a} b");
        let r = v.form.filled().expect("every field holds a value");
        assert_eq!(r.method, "PATCH");
        assert_eq!(r.headers, [("X-Id".to_owned(), "{a} b".to_owned())]);
        a.sent_here.method = Some("POST".to_owned());
        a.sent_here.headers = vec![("x-id".to_owned(), "k1".to_owned())];
        let r = SendForm::new(&a).expect("a form").filled();
        let r = r.expect("the page sent every value here");
        assert_eq!((&r.method[..], &r.headers[0].1[..]), ("POST", "k1"));
    }

    /// A newline in a submitted form's field is a CR and an LF, in each of a form's encodings, and in a request the page's
    /// code composed it stays as it was entered.
    #[test]
    fn a_forms_newlines() {
        let mut a = record();
        let Some(BodyContent::Composed(c)) = a.body.as_mut().map(|b| &mut b.content) else {
            unreachable!("record() has a composed body");
        };
        c.nodes[0].value = NodeValue::Fields(2);
        let sent = |a: &ApiRow, encoding: Encoding, door: &str| {
            let mut a = a.clone();
            a.door = door.to_owned();
            let Some(BodyContent::Composed(c)) = a.body.as_mut().map(|b| &mut b.content) else {
                unreachable!("record() has a composed body");
            };
            c.encoding = encoding;
            let mut v = SendView::new(SendForm::new(&a).expect("a form"), vec![]);
            typed(&mut v, 2, "x\ny");
            let body = v.form.filled().expect("every field holds a value").body;
            String::from_utf8(body.expect("a body")).expect("text")
        };
        assert_eq!(
            sent(&a, Encoding::Text, FORM_SUBMIT),
            "role=x\r\ny\r\npage=1\r\n"
        );
        assert_eq!(
            sent(&a, Encoding::Form, FORM_SUBMIT),
            "role=x%0D%0Ay&page=1"
        );
        assert!(sent(&a, Encoding::Multipart, FORM_SUBMIT).contains("\r\n\r\nx\r\ny\r\n--"));
        assert_eq!(sent(&a, Encoding::Form, "fetch"), "role=x%0Ay&page=1");
        assert_eq!(sent(&a, Encoding::Text, "fetch"), "role=x\ny\r\npage=1\r\n");
    }

    /// A request the page sent starts filled with what it last sent, offers what it sent before, and is that request again
    /// where nothing is changed.
    #[test]
    fn a_form_of_what_the_page_sent() {
        let example = |t: &str| Example {
            text: t.to_owned(),
            provenance: Provenance::Observed,
        };
        let mut body = record().body.expect("a body");
        let BodyContent::Composed(c) = &mut body.content else {
            unreachable!("record() has a composed body");
        };
        c.nodes.remove(1);
        c.nodes[0].value = NodeValue::Object(1);
        let o = ObservedRequest {
            kind: RequestKind::Call,
            exchanges: 2,
            destination: String::new(),
            redirected: false,
            requester: None,
            address: "https://a.test/s".to_owned(),
            params: vec![Param {
                name: "q".to_owned(),
                location: Location::Query,
                unknown: None,
                examples: vec![example("b%20c"), example("a")],
                stands: None,
                is_optional: false,
                domain: Default::default(),
            }],
            headers: vec![("Content-Type".to_owned(), "application/json".to_owned())],
            body: Some(body),
            beside: 0,
            credentialed: false,
            cookies: Vec::new(),
            outcome: Outcome::NetworkError("x".to_owned()),
        };
        let mut v = SendView::new(SendForm::sent("POST", &o).expect("a form"), vec![]);
        let r = v.form.filled().expect("every field holds a value");
        assert_eq!(r.address, "https://a.test/s?q=b%20c");
        assert_eq!(r.headers, o.headers);
        assert_eq!(r.body.as_deref(), Some(&br#"{"page":1}"#[..]));
        let values = field_values::joined(&[(0, &Leaves::of(&o))]);
        v = v.offers(&values, &HashSet::new());
        v.act(LineAct::Use(0, 1));
        typed(&mut v, 2, "2");
        let r = v.form.filled().expect("every field holds a value");
        assert_eq!(r.address, "https://a.test/s?q=a");
        assert_eq!(r.body.as_deref(), Some(&br#"{"page":2}"#[..]));
        let texts: Vec<&str> = v.form.fields[0]
            .choices
            .iter()
            .map(|of| &of.text[..])
            .collect();
        assert_eq!(texts, ["b c", "a"], "it is read decoded");
        typed(&mut v, 0, "a&b=50%");
        let r = v.form.filled().expect("every field holds a value");
        assert_eq!(r.address, "https://a.test/s?q=a%26b%3D50%25");
    }

    /// An object that the page's caller makes is a field, of which the request is JSON as it stands and as it is typed.
    #[test]
    fn a_body_that_the_caller_makes_is_a_field() {
        let mut a = record();
        let nodes = |a: &mut ApiRow| match &mut a.body.as_mut().expect("a body").content {
            BodyContent::Composed(c) => std::mem::take(&mut c.nodes),
            BodyContent::Sent(_) => unreachable!("record() has a composed body"),
        };
        let put = |a: &mut ApiRow, all| match &mut a.body.as_mut().expect("a body").content {
            BodyContent::Composed(c) => c.nodes = all,
            BodyContent::Sent(_) => unreachable!("record() has a composed body"),
        };
        let mut all = nodes(&mut a);
        all.remove(1);
        (all[0].value, all[0].is_open) = (NodeValue::Object(1), true);
        put(&mut a, all.clone());
        let of = RequestText::new(&a).members;
        let of = of.iter().map(|of| (&of.name[..], &of.value[..], of.depth));
        assert_eq!(
            of.collect::<Vec<_>>(),
            [("page", "1", 0), ("", plain_words::MORE, 0)]
        );
        assert_eq!(SendForm::new(&a).expect("a form").more, ["body"]);

        all.truncate(1);
        all[0].value = NodeValue::Object(0);
        put(&mut a, all);
        a.params[0].unknown = Some(tests_unknown(false, "location.search", &[]));
        a.params[0].examples.truncate(1);
        a.params[0].examples[0].text.clear();
        a.params[0].stands = Some(Stands {
            text: "tab-1".to_owned(),
            why: Why::Made,
        });
        let members = RequestText::new(&a).members;
        let [of] = &members[..] else {
            unreachable!("the body alone")
        };
        assert_eq!((&of.name[..], &of.value[..]), ("body", plain_words::OPEN));
        let mut v = SendView::new(SendForm::new(&a).expect("a form"), vec![]);
        let body = v.form.fields.iter().position(|of| of.part == "body");
        let (body, tab) = (body.expect("the body is a field"), 1);
        assert!(v.form.fields[body].is_open && v.form.fields[tab].is_made);
        typed(&mut v, 0, "7");
        let r = v.form.filled().expect("every field holds a value");
        assert_eq!(r.address, "https://a.test/api/users/7?tab=tab-1");
        assert_eq!(r.body.as_deref(), Some(&b"{}"[..]));
        typed(&mut v, body, r#"{"email": "a@b.test"}"#);
        let r = v.form.filled().expect("every field holds a value");
        assert_eq!(r.body.as_deref(), Some(&br#"{"email": "a@b.test"}"#[..]));
        assert_eq!(v.warning(), None);
    }

    /// A parameter that the page leaves out where it has none is no part of the request until the person has it there.
    #[test]
    fn a_parameter_that_may_be_left_out() {
        let mut a = record();
        a.body = None;
        let unknown = |name: &str| Span {
            unknown: Some(tests_unknown(
                false,
                "reply 1 to GET https://a.test/cfg",
                &[name],
            )),
            stands: Some(Stands {
                text: format!("{name}-id"),
                why: Why::Server(Some("GET /api/folders/".to_owned())),
            }),
            ..Span::default()
        };
        let optional = |name| Span {
            is_optional: true,
            ..unknown(name)
        };
        a.address = vec![
            Span::own("/api/folders/"),
            unknown("folder"),
            Span::own("/list?after="),
            optional("after"),
            Span::own("&sort=name&before="),
            optional("before"),
        ];
        let of = optional("limit");
        (a.params[0].unknown, a.params[0].stands) = (of.unknown, of.stands);
        (a.params[0].name, a.params[0].is_optional) = ("limit".to_owned(), true);
        a.params[0].examples.truncate(1);
        a.params[0].examples[0].text.clear();
        let text = RequestText::new(&a);
        assert!(
            text.address
                .ends_with("/api/folders/folder-id/list?sort=name"),
            "{}",
            text.address
        );
        assert_eq!(text.template, "/api/folders/<folder>/list?sort=name");
        let mut v = SendView::new(SendForm::new(&a).expect("a form"), vec![]);
        let shown = |v: &SendView| {
            let all = v
                .form
                .fields
                .iter()
                .map(|of| (of.name.clone(), of.is_left_out));
            all.collect::<Vec<_>>()
        };
        let named = |all: [(&str, bool); 4]| all.map(|(name, is_out)| (name.to_owned(), is_out));
        let all = [
            ("folder", false),
            ("after", true),
            ("before", true),
            ("limit", true),
        ];
        assert_eq!(shown(&v), named(all));
        assert!(
            v.form.fields[0]
                .from
                .ends_with("GET /api/folders/ lists them")
        );
        assert_eq!(
            v.form.filled().expect("all are known or left out").address,
            text.address
        );
        typed(&mut v, 1, "9");
        typed(&mut v, 3, "5");
        let address = v.form.filled().expect("all are known or left out").address;
        assert!(
            address.ends_with("/folder-id/list?after=9&sort=name&limit=5"),
            "{address}"
        );
        v.act(LineAct::LeaveOut(1));
        let address = v.form.filled().expect("all are known or left out").address;
        assert!(
            address.ends_with("/folder-id/list?sort=name&limit=5"),
            "{address}"
        );
    }

    /// The bytes of a message's field that read as a text are a field of the form, and go out as the text that the person writes there.
    #[test]
    fn a_text_of_a_message_is_a_field() {
        let mut a = record();
        let body = a.body.as_mut().expect("a body");
        body.mime = Some("application/x-protobuf".to_owned());
        let BodyContent::Composed(c) = &mut body.content else {
            unreachable!("record() has a composed body");
        };
        c.encoding = Encoding::Protobuf;
        c.nodes.truncate(2);
        c.nodes[0].value = NodeValue::Message(1);
        c.nodes[1].name = None;
        c.nodes[1].wire = Some(Wire::Field {
            number: 1,
            kind: WireKind::Len,
        });
        c.nodes[1].may_be_text = Some("ann".to_owned());
        c.nodes[1].value = NodeValue::Bytes(vec![ByteSpan {
            length: 3,
            bytes: Some(b"ann".to_vec()),
            unknown: None,
            domain: Domain::default(),
        }]);
        let members = RequestText::new(&a).members;
        assert_eq!((&members[0].value[..], members.len()), ("ann", 1));
        let mut v = SendView::new(SendForm::new(&a).expect("a form"), vec![]);
        let at = v.form.fields.iter().position(|of| of.part == "body");
        typed(&mut v, 0, "7");
        typed(&mut v, at.expect("it is a field"), "bob!");
        let r = v.form.filled().expect("every field holds a value");
        assert_eq!(r.body.as_deref(), Some(&b"\x0a\x04bob!"[..]));
    }

    /// A field of a message that this request leaves unset is one of the form where another request of the endpoint sets it.
    #[test]
    fn a_field_that_is_not_set_here_is_offered() {
        let form = |text: &str| {
            let mime = "application/json+protobuf";
            let mut a = record();
            a.headers.clear();
            a.body = Some(apiclient_zone::sent_body::read(Some(mime), text.as_bytes()));
            a
        };
        let [here, there] = [form(r#"[null,null,"x"]"#), form(r#"[null,5,"y"]"#)];
        let leaves = [&here, &there].map(Leaves::recorded);
        let values = field_values::joined(&[(0, &leaves[0]), (1, &leaves[1])]);
        let view = SendView::new(SendForm::new(&here).expect("a form"), vec![]);
        let mut v = view.offers(&values, &HashSet::new());
        let own = v.form.fields.iter().filter(|of| of.part == "body");
        let own: Vec<_> = own.map(|of| (&of.name[..], of.value.as_deref())).collect();
        assert_eq!(own, [("field 2", Some("null")), ("field 3", Some("x"))]);
        let at = v.form.fields.iter().position(|of| of.name == "field 2");
        typed(&mut v, 0, "7");
        typed(&mut v, at.expect("it is a field"), "6");
        let r = v.form.filled().expect("every field holds a value");
        assert_eq!(r.body.as_deref(), Some(&br#"[null,6,"x"]"#[..]));
    }

    /// A reply's JSON is laid out with its tokens untouched, and any other text stands as it came.
    #[test]
    fn json_is_laid_out() {
        assert_eq!(
            indented(r#"{"a":[1,{}, []],"b":"{\"x\",:\\"}"#),
            "{\n  \"a\": [\n    1,\n    {},\n    []\n  ],\n  \"b\": \"{\\\"x\\\",:\\\\\"\n}"
        );
        assert_eq!(indented("{a: 1}"), "{a: 1}");
    }

    /// A send names no document where the zone knows none, whatever the record states.
    #[test]
    fn a_form_with_no_document_sends_nothing() {
        let mut v = SendView::new(SendForm::new(&record()).expect("a form"), vec![]);
        typed(&mut v, 1, "x");
        assert!(v.request(&[]).is_err());
    }
}
