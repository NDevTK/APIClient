//! Content Security Policy Level 3 §2.2 "Policies" of a document: the policies of its `policy container` (HTML §7.1.7), which its response,
//! a `meta` element and the document that it comes from state. What they say is `csp`'s to read.
//!
//! Residual. Not covered: the reports that `report-to` names and `ReportingObserver`, and the place of a violation by an element of the
//! markup that is neither a script nor a style. The next diff builds: Reporting API §3's endpoints and its queue. Absence shows as: no request
//! to an endpoint of `Reporting-Endpoints` where Chrome sends one.

use crate::address::{self, Resolved};
use crate::base64;
use crate::body::{self, Response};
use crate::cookie;
use crate::event::{self, flag};
use crate::frames;
use crate::handler;
use crate::headers::Headers;
use crate::html_element;
use crate::member::{Thread, web};
use crate::reporting;
use crate::request::{self, How, Request, SourceGuard, Use};
use crate::root;
use crate::script;
use crate::source_set;
use crate::target::OUTSIDE;
use crate::tasks;
use crate::tree::is_connected;
use crate::trusted_types;
use crate::window::{self, Window};
use crypto::digest::EvpMd;
use csp::mixed_content::{self, Mixed};
use csp::sandbox::Flags;
use csp::{Algorithm, Inline, Load, Policy as Parsed};
use encoding::Encoding;
use renderer_base::Text;
use renderer_dom::attributes::Attributes;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Tree, attributes};
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::assumed::Assumed;
use renderer_js::builtins::function_::Compiles;
use renderer_js::builtins::json;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use std::sync::Arc;
use url::Url;

record! {
    /// §2.2 "content security policy object".
    pub struct Policy = 150 {
        /// Its "disposition": 1 for "enforce", 0 for "report".
        pub is_enforced: u16,
        /// Its "source": 1 where a `meta` element states it.
        pub is_meta: u32,
        /// As it was stated, without the space around it.
        pub text: Value,
        /// Its "self-origin", serialized.
        pub own: Value,
    }
}

record! {
    /// HTML §7.1.7 "policy container".
    pub struct Container = 152 {
        gap: u16,
        /// The status of the response that the document came with, and 0 for one that none brought.
        status: u32,
        /// Its "CSP list".
        policies: List<Value>,
        /// The reports of violations that were sent, each once.
        reported: List<Value>,
        /// Trusted Types §2.3.2 TrustedTypePolicyFactory: its "created policy names", and its "default policy" or a hole.
        types: List<Value>,
        default_types: Value,
    }
}

impl Container {
    /// "Clone a policy container".
    pub fn copy(mem: &mut Mem, of: Ref<Container>) -> Ref<Container> {
        let all: Vec<Value> = mem.get(of).policies.iter(mem).collect();
        let policies = List::default().extend(mem, all);
        let (r, new) = mem.make::<Container>(0);
        new.policies = policies;
        r
    }
}

/// That of the window, which is made if it has none.
fn container(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Container> {
    let window = window::window(interpreter, mem);
    mem.get(window).container.some().unwrap_or_else(|| {
        let r = mem.make::<Container>(0).0;
        mem.edit(window).container = r;
        r
    })
}

/// The policies of the window's document.
fn list(mem: &Mem, window: Ref<Window>) -> Cells<Value> {
    let container = mem.get(window).container;
    container
        .some()
        .map_or(Cells::default(), |of| *mem.get(of).policies)
}

/// All of them as headers state them, for who has them from this document.
pub fn stated(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<(bool, String)> {
    let said = |v: Value| {
        let of = mem.get(at(v));
        let text = text::whole(interpreter.store, mem, of.text).to_string();
        (of.is_enforced != 0, text)
    };
    let list = list(mem, window::window(interpreter, mem));
    list.iter(mem).map(said).collect()
}

/// The names of the headers, each with whether what it states is enforced, in the order of §2.2.2 "Parse a response's CSPs".
pub const HEADERS: [(&str, bool); 2] = [
    ("content-security-policy", true),
    ("content-security-policy-report-only", false),
];

fn at(v: Value) -> Ref<Policy> {
    v.as_handle::<{ tag::STATE }, _>()
        .expect("a list of policies")
}

/// The page's document came with these headers and this status. `own`: the origin that 'self' is there, if that is not the document's.
pub fn begin(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    (headers, own): (&[(bool, &str)], &str),
    status: u32,
) {
    let container = container(interpreter, mem);
    mem.edit(container).status = status;
    let own = match own {
        "" => own_of(interpreter, mem),
        own => Value::name(interpreter.store.name(own).0),
    };
    state(interpreter, mem, headers, own);
}

/// The window's document has these too, one header after the other.
fn state(interpreter: &Interpreter<'_>, mem: &mut Mem, headers: &[(bool, &str)], own: Value) {
    for (is_enforced, header) in headers {
        let all = csp::split(header).filter(|text| Parsed::parse(text).is_some());
        for text in all {
            add(interpreter, mem, text, (*is_enforced, false), own);
        }
    }
}

/// The same of the response that brought it, whose status it is told of.
pub fn of_reply(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Response>) {
    let (headers, status) = (body::headers(mem, r), body::parts(mem, r).1);
    let container = container(interpreter, mem);
    mem.edit(container).status = status.into();
    for (name, is_enforced) in HEADERS {
        if let Some(value) = Headers::get(interpreter.store, mem, headers, name) {
            let value = text::whole(interpreter.store, mem, value).to_string();
            let own = own_of(interpreter, mem);
            state(interpreter, mem, &[(is_enforced, &value)], own);
        }
    }
}

/// What 'self' of a new policy is: the origin of the document's address, also where the document has an opaque one, as in a sandbox. A
/// document whose address has none has that of the policies it inherited.
fn own_of(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Value {
    let own = window::origin(interpreter, mem);
    if text::whole(interpreter.store, mem, own).to_string() != "null" {
        return own;
    }
    let address = window::visited(interpreter, mem, "location.href");
    let url = Url::parse(&address, None).filter(|url| matches!(url.scheme(), "http" | "https"));
    if let Some(url) = url {
        let origin = url.origin().to_string();
        return Value::name(interpreter.store.name(&origin).0);
    }
    let inherited = list(mem, window::window(interpreter, mem)).get(mem, 0);
    inherited.map_or(own, |of| mem.get(at(of)).own)
}

fn add(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    text: &str,
    (is_enforced, is_meta): (bool, bool),
    own: Value,
) {
    let (r, new) = mem.make::<Policy>(0);
    (new.is_enforced, new.is_meta) = (is_enforced.into(), is_meta.into());
    new.text = Value::name(interpreter.store.name(text).0);
    new.own = own;
    let container = container(interpreter, mem);
    let all = std::mem::take(&mut mem.edit(container).policies)
        .push(mem, Value::handle::<{ tag::STATE }, _>(r));
    mem.edit(container).policies = all;
}

/// HTML §4.2.5.3 Pragma directives, the "Content security policy state": a meta element came into the window's document, or an attribute of
/// it changed there, which Chrome 159 takes for another policy.
pub fn meta(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let store: &Store = interpreter.store;
    let get = |name| {
        let v = attributes::get(mem, r, QName::plain(store.name(name)))?;
        Some(text::whole(store, mem, v).to_string())
    };
    let is_one = |word: String| word.eq_ignore_ascii_case(HEADERS[0].0);
    if !get("http-equiv").is_some_and(is_one) || !is_in_head(interpreter, mem, r) {
        return;
    }
    let content = get("content").unwrap_or_default();
    for text in csp::split(&content).filter(|text| Parsed::of_meta(text).is_some()) {
        let own = own_of(interpreter, mem);
        add(interpreter, mem, text, (true, true), own);
    }
}

fn is_in_head(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> bool {
    let document = window::document(interpreter, mem);
    let head = crate::document::head(mem, document);
    std::iter::successors(Some(r), |r| mem.get(*r).parent().some()).any(|r| r == head)
}

/// The policies of the window's document, each with what it says.
fn all(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<(Ref<Policy>, Arc<Parsed>)> {
    all_of(interpreter, mem, window::window(interpreter, mem))
}

fn all_of(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    window: Ref<Window>,
) -> Vec<(Ref<Policy>, Arc<Parsed>)> {
    let all = list(mem, window);
    let all = all.iter(mem).map(at);
    all.map(|r| (r, parsed(interpreter, mem, r))).collect()
}

fn parsed(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Policy>) -> Arc<Parsed> {
    let of = mem.get(r);
    let name = Name(of.text.as_name().expect("it was made one"));
    let thread = interpreter.thread.downcast_ref::<Thread>();
    let known = &thread.expect("a thread with this crate's tables").policies;
    let mut known = known.borrow_mut();
    let parsed = known.entry((name, of.is_meta != 0)).or_insert_with(|| {
        let text = interpreter.store.text(name).to_string();
        let parsed = match of.is_meta {
            0 => Parsed::parse(&text),
            _ => Parsed::of_meta(&text),
        };
        Arc::new(parsed.expect("it was one as it was stated"))
    });
    parsed.clone()
}

/// §6.3.2 `sandbox`: what the window's policies that are enforced forbid by it.
pub fn sandbox(interpreter: &Interpreter<'_>, mem: &Mem) -> Flags {
    let all = all(interpreter, mem).into_iter();
    let enforced = all.filter(|(r, _)| mem.get(*r).is_enforced != 0);
    let words = enforced.filter_map(|(_, parsed)| parsed.sandbox());
    words.fold(Flags::NONE, |all, of| all.with(Flags::of(Some(&of))))
}

/// §2.4 "Violations", as far as the act that violates says it.
struct Act {
    directive: &'static str,
    /// Its "resource", as `blockedURI` has it.
    resource: String,
    /// Its "element", or none.
    element: Ref<Node>,
    /// The source, of which a policy with 'report-sample' tells a part, and one of Trusted Types always.
    source: Option<Text>,
    /// Trusted Types §4.2.4: the name of the sink, which stands before that part.
    sink: Option<String>,
}

/// Asks each policy whether it blocks the act, and reports each that does. The text of the first directive that is enforced and does.
fn judge(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    act: &Act,
    blocks: &mut dyn FnMut(&Parsed, Option<&Url>) -> bool,
) -> Option<String> {
    let mut refused = None;
    for (r, parsed) in all(interpreter, mem) {
        let own = text::whole(interpreter.store, mem, mem.get(r).own).to_string();
        if !blocks(&parsed, Url::parse(&own, None).as_ref()) {
            continue;
        }
        violates(interpreter, mem, (r, &parsed), act);
        if mem.get(r).is_enforced != 0 && refused.is_none() {
            let of = parsed
                .governs(act.directive)
                .or(parsed.directive(act.directive));
            refused = Some(of.map_or(String::new(), ToString::to_string));
        }
    }
    refused
}

fn has_none(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    list(mem, window::window(interpreter, mem)).is_empty()
}

const POLICY: u32 = 0;
const DIRECTIVE: u32 = 1;
const RESOURCE: u32 = 2;
const ELEMENT: u32 = 3;
const SAMPLE: u32 = 4;
/// A `Row` of the script's address, the line and the column, which is empty where no script did it.
const PLACE: u32 = 5;

/// §5.5 "Report a violation", whose task `report` is.
fn violates(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    (r, parsed): (Ref<Policy>, &Parsed),
    act: &Act,
) {
    let place = wanted_place(interpreter, mem);
    let is_told = matches!(act.directive, SINKS | TYPES) || parsed.samples(act.directive);
    let source = act.source.as_ref().filter(|_| is_told);
    let sink = act
        .sink
        .iter()
        .flat_map(|sink| sink.encode_utf16().chain([0x7C]));
    let mut sample: Vec<u16> = sink.collect();
    sample.extend(source.into_iter().flat_map(|text| text.units().take(40)));
    let name = |text: &str| Value::name(interpreter.store.name(text).0);
    let cells = [
        Value::handle::<{ tag::STATE }, _>(r),
        name(act.directive),
        name(&act.resource),
        node::value(act.element),
        text::of_units(mem, &sample),
        Row::value(place),
    ];
    let cells = List::default().extend(mem, cells);
    let violation = Row::of(mem, cells);
    // Those who observe reports hear of it before the event, as in Chrome 159.
    let fields = fields(interpreter, mem, violation, r);
    let body = observed(interpreter, mem, &fields);
    let destination = parsed.directive("report-to");
    let destination = destination.and_then(|of| of.value.first());
    let to = (KIND, destination.map_or("", |name| &name[..]));
    reporting::generate(interpreter, mem, to, (BODY, &body, place));
    let violation = Row::value(violation);
    let machine = web(interpreter.store).violation;
    tasks::queue(interpreter, mem, machine, [violation]);
}

/// §5.4 "Strip URL for use in reports", where Chrome 159 keeps the address of a socket as well.
pub fn stripped(address: &str) -> String {
    let Some(url) = Url::parse(address, None) else {
        return address.to_owned();
    };
    if !matches!(url.scheme(), "http" | "https" | "ws" | "wss") {
        return url.scheme().to_owned();
    }
    let whole = url.to_string();
    let whole = whole.split('#').next().expect("a first part");
    match whole.split_once('@') {
        Some((before, rest)) if !url.username().is_empty() || !url.password().is_empty() => {
            let scheme = before.split("//").next().expect("a first part");
            format!("{scheme}//{rest}")
        }
        _ => whole.to_owned(),
    }
}

/// The task of a violation, the `Row` in `A`: the event, and what is sent to the addresses of `report-uri`.
pub fn report(s: &mut Step<'_, '_>) -> Next {
    let cells = *s.mem.get(s.row(A)).cells;
    let at = |i| cells.get(s.mem, i).expect("each part of a violation");
    let policy = self::at(at(POLICY));
    if s.stage() != 0 {
        sends(s, policy);
        return Next::Return(Value::UNDEFINED);
    }
    let window = window::window(s.interpreter, s.mem);
    let document = window::document(s.interpreter, s.mem);
    let element = node::of_value(at(ELEMENT));
    let is_its = |r: &Ref<Node>| is_connected(s.mem, *r) && s.mem.get(*r).owner() == document;
    let target = match element.some().filter(is_its) {
        Some(element) => element,
        None if !s.mem.get(window).worker.is_none() => {
            s.interpreter.intrinsic(s.mem, Intrinsic::Global)
        }
        None => document,
    };
    let fields = fields(s.interpreter, s.mem, s.row(A), policy);
    let mut given: Vec<(&str, Value)> = Vec::new();
    for (name, value) in &fields.texts {
        given.push((name, text::of_str(s.mem, value)));
    }
    given.push(("sample", fields.sample));
    let numbers = fields.numbers.map(|(name, value)| {
        let value = Value::number(value.unwrap_or(0.0));
        (name, value)
    });
    given.extend(numbers);
    let flags = flag::BUBBLES | flag::COMPOSED;
    let (home, kind) = (
        Home::SecurityPolicyViolationEvent,
        "securitypolicyviolation",
    );
    let new = event::create(s.interpreter, s.mem, home, kind, flags, &given);
    let given = [
        Value::object(new),
        Value::object(target),
        Value::int(OUTSIDE),
    ];
    s.run(web(s.interpreter.store).dispatch, given, OWN, 1)
}

/// The address of a script as Chrome 159 says it, which leaves its query out too, and says nothing of what is no address.
pub fn source_file(address: String) -> String {
    match Url::parse(&address, None) {
        None => String::new(),
        Some(_) => {
            let whole = stripped(&address);
            whole.split('?').next().expect("a first part").to_owned()
        }
    }
}

/// What the event and the report say of a violation, by the names of the event's members.
struct Fields {
    texts: [(&'static str, String); 8],
    sample: Value,
    /// None for the place of what no script did.
    numbers: [(&'static str, Option<f64>); 3],
}

/// Those of the violation in this `Row`.
fn fields(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    violation: Ref<Row>,
    policy: Ref<Policy>,
) -> Fields {
    let container = container(interpreter, mem);
    let status = mem.get(container).status;
    let store: &Store = interpreter.store;
    let cells = *mem.get(violation).cells;
    let at = |i| cells.get(mem, i).expect("each part of a violation");
    let text = |v| text::whole(store, mem, v).to_string();
    let visited = |name| window::visited(interpreter, mem, name);
    let place = *mem.get(Row::at(at(PLACE))).cells;
    let number = |i| place.get(mem, i).and_then(Value::as_number);
    let source = place.get(mem, 0).map_or(String::new(), text);
    let referrer = visited("document.referrer");
    let directive = text(at(DIRECTIVE));
    let is_enforced = mem.get(policy).is_enforced != 0;
    let reports = |address: String| match address.is_empty() {
        true => address,
        false => stripped(&address),
    };
    Fields {
        texts: [
            ("documentURI", stripped(&visited("location.href"))),
            ("referrer", reports(referrer)),
            ("blockedURI", text(at(RESOURCE))),
            ("violatedDirective", directive.clone()),
            ("effectiveDirective", directive),
            ("originalPolicy", text(mem.get(policy).text)),
            ("disposition", disposition(is_enforced)),
            ("sourceFile", source_file(source)),
        ],
        sample: at(SAMPLE),
        numbers: [
            ("statusCode", Some(status.into())),
            ("lineNumber", number(1)),
            ("columnNumber", number(2)),
        ],
    }
}

/// The type and the body of the reports of §5.5.
const KIND: &str = "csp-violation";
const BODY: Home = Home::CSPViolationReportBody;

/// The body of the report of a violation: a value for each of `reporting::VIOLATION`, null for its place.
fn observed(interpreter: &Interpreter<'_>, mem: &mut Mem, fields: &Fields) -> [Value; 11] {
    let store: &Store = interpreter.store;
    let text = |name: &str| {
        let own = match name {
            "documentURL" => "documentURI",
            "blockedURL" => "blockedURI",
            name => name,
        };
        let found = fields.texts.iter().find(|(of, _)| *of == own)?;
        Some(&found.1)
    };
    reporting::VIOLATION.map(|name| match text(name) {
        Some(_) if name == "sourceFile" => Value::NULL,
        Some(text) => Value::name(store.name(text).0),
        None if name == "sample" => {
            Value::name(store.intern(text::whole(store, mem, fields.sample)).0)
        }
        None => {
            let (_, number) = fields
                .numbers
                .iter()
                .find(|(of, _)| *of == name)
                .expect("one of them");
            number.map_or(Value::NULL, Value::number)
        }
    })
}

/// §5.5, its last steps: a request to each address of `report-uri`, unless `report-to` stands beside it. Chrome 159 sends one report once.
fn sends(s: &mut Step<'_, '_>, policy: Ref<Policy>) {
    let parsed = parsed(s.interpreter, s.mem, policy);
    let Some(to) = parsed
        .directive("report-uri")
        .filter(|_| parsed.directive("report-to").is_none())
    else {
        return;
    };
    let store: &Store = s.interpreter.store;
    let fields = fields(s.interpreter, s.mem, s.row(A), policy);
    let body = body_of(&fields, &text::whole(store, s.mem, fields.sample));
    let container = container(s.interpreter, s.mem);
    let sent = *s.mem.get(container).reported;
    let body = store.name(&body);
    let is_known = sent.iter(s.mem).any(|v| v == Value::name(body.0));
    if is_known {
        return;
    }
    let sent = std::mem::take(&mut s.mem.edit(container).reported).push(s.mem, Value::name(body.0));
    s.mem.edit(container).reported = sent;
    let base = window::visited(s.interpreter, s.mem, "location.href");
    let base = Url::parse(&base, None);
    send_to(s.interpreter, s.mem, (&to.value, base.as_ref()), body, None);
}

/// §5.3 "Obtain the deprecated serialization of violation" goes to each of these addresses. `policy`: the referrer policy, where it is not the
/// document's.
fn send_to(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (addresses, base): (&[String], Option<&Url>),
    body: Name,
    policy: Option<&str>,
) {
    let store: &Store = interpreter.store;
    for word in addresses {
        let url = Url::parse(word, base).filter(|url| matches!(url.scheme(), "http" | "https"));
        let Some(url) = url else {
            continue;
        };
        let how = How {
            mode: How::NO_CORS,
            redirect: 1,
            ..How::FETCH
        };
        let to = Value::name(store.name(&url.to_string()).0);
        let r = Request::new(interpreter, mem, to, how);
        let headers = mem.get(r).headers;
        body::typed(store, mem, headers, "application/csp-report");
        let text = store.text(body).to_string();
        let bytes: Vec<u16> = text.bytes().map(u16::from).collect();
        let bytes = text::of_units(mem, &bytes);
        let new = mem.edit(r);
        (new.method, new.body) = (Value::name(store.name("POST").0), bytes);
        new.keepalive = 1;
        if let Some(policy) = policy {
            new.policy = Value::name(store.name(policy).0);
        }
        new.set_purpose(Use::Report);
        request::ask(interpreter, mem, r);
    }
}

/// The same where `frame-ancestors` of the document that came for a frame, at `own` and with these `endpoints` in its header, forbids those around
/// it: no event tells of it, and the report names no address but the document's origin.
pub fn reports_frame(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (is_enforced, text, policy): &(bool, String, Parsed),
    (own, endpoints): (&Url, &str),
    status: u16,
) {
    let (origin, directive) = (format!("{}/", own.origin()), "frame-ancestors".to_owned());
    let fields = Fields {
        texts: [
            ("documentURI", origin.clone()),
            ("referrer", String::new()),
            ("blockedURI", origin),
            ("violatedDirective", directive.clone()),
            ("effectiveDirective", directive),
            ("originalPolicy", text.clone()),
            ("disposition", disposition(*is_enforced)),
            ("sourceFile", String::new()),
        ],
        sample: Value::name(Name::EMPTY.0),
        numbers: [
            ("statusCode", Some(status.into())),
            ("lineNumber", None),
            ("columnNumber", None),
        ],
    };
    if let Some(to) = policy.directive("report-to") {
        let body = observed(interpreter, mem, &fields);
        let to = (KIND, to.value.first().map_or("", |name| &name[..]));
        reporting::generate_for_none(interpreter, mem, (own, endpoints), to, (BODY, &body));
    } else if let Some(to) = policy.directive("report-uri") {
        let body = interpreter.store.name(&body_of(&fields, &Text::from("")));
        let to = (&to.value[..], Some(own));
        send_to(interpreter, mem, to, body, Some("no-referrer"));
    }
}

fn disposition(is_enforced: bool) -> String {
    if is_enforced { "enforce" } else { "report" }.to_owned()
}

pub fn quoted(text: &Text) -> String {
    let mut out = Vec::new();
    json::quote(&text.units().collect::<Vec<u16>>(), &mut out);
    Text::from_units(&out).to_string()
}

/// §5.3 "Obtain the deprecated serialization of violation", in Chrome's order.
fn body_of(fields: &Fields, sample: &Text) -> String {
    let mut out = String::from("{\"csp-report\":{");
    let of = |name: &str| {
        let mut all = fields.texts.iter();
        let found = all.find(|(of, _)| *of == name);
        &found.expect("one of the texts").1[..]
    };
    let mut add = |name: &str, value: &str| {
        if !out.ends_with('{') {
            out.push(',');
        }
        out += &format!("\"{name}\":{value}");
    };
    let quoted = |text: &str| quoted(&Text::from(text));
    for (name, member) in [
        ("document-uri", "documentURI"),
        ("referrer", "referrer"),
        ("violated-directive", "violatedDirective"),
        ("effective-directive", "effectiveDirective"),
        ("original-policy", "originalPolicy"),
        ("disposition", "disposition"),
        ("blocked-uri", "blockedURI"),
    ] {
        add(name, &quoted(of(member)));
    }
    let [status, line, column] = fields.numbers.map(|(_, number)| number);
    if let (Some(line), Some(column)) = (line, column) {
        add("line-number", &line.to_string());
        add("column-number", &column.to_string());
        add("source-file", &quoted(of("sourceFile")));
    }
    add("status-code", &status.unwrap_or(0.0).to_string());
    let sample = self::quoted(sample);
    add("script-sample", &sample);
    out + "}}"
}

/// §6.8.1 "Get the effective directive for request": those that judge it, one after the other. Chrome 159 judges what an object or an embed
/// element shows as a frame as well.
fn directives(mem: &Mem, r: Ref<Request>) -> &'static [&'static str] {
    use Use::{
        Async, Backdrop, Beacon, BlockingStyle, Blocks, Databases, Deferred, Drawing, Events,
        Exchange, Fetch, Font, Frame, FrameLoads, Image, Import, Imported, JsonModule, Kept,
        LazyImage, Locks, Media, Module, Navigation, Ordered, Pauses, Prefetch,
        RenderBlockingStyle, Report, Says, Serves, Shown, Socket, Style, StyleModule, TextModule,
        Track, Weighs, Window, Worker,
    };
    let of = mem.get(r);
    match of.purpose() {
        Module if of.is_of_a_worker() => &["worker-src"],
        Blocks | Deferred | Async | Ordered | Module | Imported => &["script-src-elem"],
        Image | LazyImage | Backdrop | Drawing => &["img-src"],
        Style | BlockingStyle | RenderBlockingStyle | Import | StyleModule => &["style-src-elem"],
        Fetch | Exchange | Pauses | Beacon | Socket | Events | JsonModule | TextModule => {
            &["connect-src"]
        }
        Font => &["font-src"],
        Track | Media => &["media-src"],
        Worker => &["worker-src"],
        Prefetch => &["default-src"],
        // That of a window that a script opened is no frame's.
        Frame if of.element.is_none() => &[],
        Frame if is_plugin(mem, of.element) => &["object-src", "frame-src"],
        Frame => &["frame-src"],
        Navigation | Window | FrameLoads | Shown | Says | Report | Kept | Serves | Databases
        | Locks | Weighs => &[],
    }
}

fn is_plugin(mem: &Mem, element: Ref<Node>) -> bool {
    let names = [QName::html(Name::OBJECT), QName::html(Name::EMBED)];
    element
        .some()
        .is_some_and(|element| names.contains(&mem.get(element).name()))
}

/// What of a request the policies look at, as texts.
struct Asked {
    address: String,
    url: Option<Url>,
    nonce: String,
    integrity: String,
    is_parsers: bool,
    directives: &'static [&'static str],
}

impl Asked {
    fn of(store: &Store, mem: &Mem, r: Ref<Request>) -> Asked {
        let of = mem.get(r);
        let whole = |v| text::whole(store, mem, v).to_string();
        let address = whole(of.address);
        Asked {
            url: Url::parse(&address, None),
            address,
            nonce: Some(of.nonce)
                .filter(|v| *v != Value::HOLE)
                .map_or(String::new(), whole),
            integrity: whole(of.integrity),
            is_parsers: of.is_parsers != 0,
            directives: directives(mem, r),
        }
    }

    fn load(&self, directive: &'static str) -> Option<Load<'_>> {
        Some(Load {
            directive,
            url: self.url.as_ref()?,
            redirects: 0,
            nonce: &self.nonce,
            integrity: &self.integrity,
            is_parsers: self.is_parsers,
        })
    }

    fn act(&self, directive: &'static str) -> Act {
        let is_served = self.address.starts_with("http");
        Act {
            directive,
            resource: match directive {
                // Chrome 159 says nothing of the address of a frame that no server is asked for.
                "frame-src" if !is_served => String::new(),
                _ => stripped(&self.address),
            },
            element: Ref::NONE,
            source: None,
            sink: None,
        }
    }
}

/// Upgrade Insecure Requests §4.1 "Upgrade request to a potentially trustworthy URL, if appropriate": a request goes to `https:` where a policy
/// of its document has the directive, or one of a document around that. A navigation of the page does only to the host that it is at, which
/// is its "upgrade insecure navigations set".
pub fn upgrade(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) {
    let of = mem.get(r);
    let to = upgraded(interpreter, mem, of.address, of.purpose());
    let to = to.or_else(|| {
        let of = mem.get(r);
        let is_upgradeable = match of.purpose() {
            Use::Image | Use::LazyImage => {
                let element = of.element.some();
                !element.is_some_and(|element| source_set::is_used(interpreter, mem, element))
            }
            Use::Backdrop | Use::Media => true,
            _ => false,
        };
        let address = is_upgradeable.then_some(of.address)?;
        unmixed(interpreter, mem, address)
    });
    if let Some(to) = to {
        mem.edit(r).address = to;
    }
}

/// Mixed Content §4.1: the address by `https:` of a picture, a sound or a video, where the document may not have it by plain HTTP. The zone does the
/// same at each hop, and blocks what may not be had at all; the page reads this one of its element, and a policy judges it.
pub fn unmixed(interpreter: &Interpreter<'_>, mem: &mut Mem, address: Value) -> Option<Value> {
    if becomes(interpreter, mem, address, true) != Mixed::Upgraded {
        return None;
    }
    let store: &Store = interpreter.store;
    let rest = text::len(store, mem, address) - 4;
    let rest = text::cut(store, mem, address, 4, rest);
    let scheme = Value::name(store.name("https").0);
    text::join(store, mem, scheme, rest).ok()
}

/// What becomes of a request for this address of the document whose realm runs: Mixed Content §4.3 looks at it and at those around it.
pub fn becomes(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    address: Value,
    is_upgradeable: bool,
) -> Mixed {
    let store: &Store = interpreter.store;
    let whole = text::whole(store, mem, address).to_string();
    let url = Url::parse(&whole, None).filter(|url| matches!(url.scheme(), "http" | "ws"));
    let Some(url) = url else {
        return Mixed::Goes;
    };
    let is_https = |v| text::whole(store, mem, v).to_string().starts_with("https:");
    let around = std::iter::successors(Some(frames::current(interpreter, mem)), |frame| {
        frames::above(mem, *frame)
    });
    let mut windows = around
        .filter_map(|frame| mem.get(frame).realm.some())
        .map(|realm| window::of_realm(mem, realm));
    let is_prohibited = window::is_of_https(interpreter, mem)
        || windows.any(|window| is_https(window::held_by(mem, window, "location.origin")))
        || root::origins(interpreter, mem).into_iter().any(is_https);
    match is_prohibited {
        true => mixed_content::becomes(&url, is_upgradeable),
        false => Mixed::Goes,
    }
}

/// The address that a request for this one goes to in its place.
pub fn upgraded(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    given: Value,
    purpose: Use,
) -> Option<Value> {
    if matches!(purpose, Use::FrameLoads | Use::Shown | Use::Says) {
        return None;
    }
    let around = std::iter::successors(Some(frames::current(interpreter, mem)), |frame| {
        frames::above(mem, *frame)
    });
    let mut windows = around
        .filter_map(|frame| mem.get(frame).realm.some())
        .map(|realm| window::of_realm(mem, realm));
    let upgrades = |window: Ref<Window>| {
        let container = mem.get(window).container.some();
        container.is_some_and(|of| {
            let mut all = mem.get(of).policies.iter(mem).map(at);
            all.any(|r| {
                mem.get(r).is_enforced != 0
                    && parsed(interpreter, mem, r)
                        .directive("upgrade-insecure-requests")
                        .is_some()
            })
        })
    };
    if !windows.any(upgrades) {
        return None;
    }
    let store: &Store = interpreter.store;
    let whole = text::whole(store, mem, given).to_string();
    let url = Url::parse(&whole, None).filter(|url| matches!(url.scheme(), "http" | "ws"))?;
    let host = url.host_str().unwrap_or("");
    let is_elsewhere = || host != window::host(interpreter, mem);
    if cookie::is_local(host) || purpose == Use::Navigation && is_elsewhere() {
        return None;
    }
    let before = url.scheme().len() as u32;
    let rest = text::cut(
        store,
        mem,
        given,
        before,
        text::len(store, mem, given) - before,
    );
    let scheme = Value::name(store.name(&format!("{}s", url.scheme())).0);
    text::join(store, mem, scheme, rest).ok()
}

/// §4.1.2 "Should request be blocked by Content Security Policy?", where nothing followed a redirect yet.
pub fn blocks(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>) -> bool {
    if has_none(interpreter, mem) {
        return false;
    }
    let asked = Asked::of(interpreter.store, mem, r);
    let is_blocked = asked.directives.iter().any(|directive| {
        let Some(load) = asked.load(directive) else {
            return false;
        };
        let act = asked.act(directive);
        let refused = judge(interpreter, mem, &act, &mut |policy, own| {
            policy.blocks_load(&load, own)
        });
        refused.is_some()
    });
    let given = mem.get(r).address;
    if is_blocked && text::has_parts(interpreter.store, mem, given) {
        Assumed::Policy.mark(mem, interpreter.path);
    }
    is_blocked
}

/// Whether a policy would block what is asked for ahead of its element, of which nobody is told: the element's own request is judged.
pub fn blocks_ahead(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> bool {
    is_against(interpreter, mem, r, |of| of.is_enforced != 0)
}

/// Whether the request violates a policy, one that only reports too, of which nobody is told either.
pub fn would_violate(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> bool {
    is_against(interpreter, mem, r, |_| true)
}

fn is_against(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    r: Ref<Request>,
    counts: impl Fn(&Policy) -> bool,
) -> bool {
    let asked = Asked::of(interpreter.store, mem, r);
    let blocks = |directive: &&'static str| {
        let Some(load) = asked.load(directive) else {
            return false;
        };
        let mut all = all(interpreter, mem).into_iter();
        all.any(|(r, parsed)| {
            let own = text::whole(interpreter.store, mem, mem.get(r).own).to_string();
            let own = Url::parse(&own, None);
            counts(mem.get(r)) && parsed.blocks_load(&load, own.as_ref())
        })
    };
    asked.directives.iter().any(blocks)
}

/// The policies whose directive for the request goes by the address, each with that. Those that a script adds stand behind the others.
fn guarding(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    window: Ref<Window>,
    asked: &Asked,
) -> Vec<(Ref<Policy>, Arc<Parsed>, &'static str)> {
    let mut found = Vec::new();
    for (r, parsed) in all_of(interpreter, mem, window) {
        for directive in asked.directives {
            let load = asked.load(directive);
            if load.is_some_and(|load| parsed.guard(&load).is_some()) {
                found.push((r, parsed.clone(), *directive));
            }
        }
    }
    found
}

/// [`Sent::guards`](crate::request::Sent::guards).
pub fn guards(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Request>) -> Vec<SourceGuard> {
    let window = window::of_realm(mem, request::client(interpreter, mem, r));
    if list(mem, window).is_empty() {
        return Vec::new();
    }
    let asked = Asked::of(interpreter.store, mem, r);
    let address = text::whole(interpreter.store, mem, mem.get(r).address).to_string();
    if mem.get(r).purpose() == Use::Frame && !address.starts_with("http") {
        // The document has them itself.
        let all = list(mem, window).iter(mem).map(|of| mem.get(at(of)));
        let text = |v| text::whole(interpreter.store, mem, v).to_string();
        let all = all.map(|of| SourceGuard {
            is_enforced: of.is_enforced != 0,
            words: text(of.text),
            own: text(of.own),
        });
        return all.collect();
    }
    let all = guarding(interpreter, mem, window, &asked).into_iter();
    let all = all.map(|(r, parsed, directive)| {
        let load = asked.load(directive).expect("it has an address");
        let of = parsed.guard(&load).expect("it guards the request");
        SourceGuard {
            is_enforced: mem.get(r).is_enforced != 0,
            words: of.value.join(" "),
            own: text::whole(interpreter.store, mem, mem.get(r).own).to_string(),
        }
    });
    all.collect()
}

/// An address that a redirect led the request to did not match these of its guards. §2.4.2: the violation names the address that the page
/// asked for, and never the other, which the page is not to learn.
pub fn violated(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, which: &[u32]) {
    if which.is_empty() {
        return;
    }
    request::by_its_client(interpreter, mem, r, |interpreter, mem| {
        let asked = Asked::of(interpreter.store, mem, r);
        let window = window::window(interpreter, mem);
        let all = guarding(interpreter, mem, window, &asked);
        for which in which {
            let (policy, parsed, directive) = &all[*which as usize];
            violates(interpreter, mem, (*policy, parsed), &asked.act(directive));
        }
    });
}

/// What is judged next stands where the parser met the text of the element.
fn stands_in_markup(interpreter: &Interpreter<'_>, mem: &mut Mem, element: Ref<Node>) {
    let place = element.some().and_then(|of| node::text_place(mem, of));
    if let Some(place) = place {
        let address = window::visited(interpreter, mem, "location.href");
        let [line, column] = place.map(|of| Value::int(of as i32));
        let cells = [text::of_str(mem, &address), line, column];
        let cells = List::default().extend(mem, cells);
        interpreter.wants_place.set(Row::of(mem, cells));
    }
}

/// Where what runs stands, for what it leads to in a task of its own: a `Row` for `comes_from`, or a hole where no policy would ask.
pub fn stands_here(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Value {
    if has_none(interpreter, mem) {
        return Value::HOLE;
    }
    Row::value(wanted_place(interpreter, mem))
}

pub fn comes_from(interpreter: &Interpreter<'_>, place: Value) {
    if place != Value::HOLE {
        interpreter.wants_place.set(Row::at(place));
    }
}

/// The `Row` that `Interpreter::place_of_step` fills at the end of the step.
fn wanted_place(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Row> {
    interpreter.wants_place.get().some().unwrap_or_else(|| {
        let row = Row::of(mem, List::default());
        interpreter.wants_place.set(row);
        row
    })
}

/// §4.2.3 "Should element's inline type behavior be blocked by Content Security Policy?", and for a `javascript:` address what §4.2.4 asks.
pub fn blocks_inline(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (element, is_parsers): (Ref<Node>, bool),
    kind: Inline,
    source: Value,
) -> bool {
    if has_none(interpreter, mem) {
        return false;
    }
    if is_parsers {
        stands_in_markup(interpreter, mem, element);
    }
    let nonce = element
        .some()
        .and_then(|element| nonce_of(interpreter, mem, element));
    let store: &Store = interpreter.store;
    let nonce = nonce.map(|v| text::whole(store, mem, v).to_string());
    let source = text::whole(store, mem, source);
    let mut digest = |algorithm: Algorithm| {
        let of = match algorithm {
            Algorithm::Sha256 => EvpMd::Sha256,
            Algorithm::Sha384 => EvpMd::Sha384,
            Algorithm::Sha512 => EvpMd::Sha512,
        };
        base64::encoded(&of.digest(source.to_string().as_bytes()))
    };
    let act = Act {
        directive: kind.directive(),
        resource: "inline".to_owned(),
        element,
        source: Some(source.clone()),
        sink: None,
    };
    judge(interpreter, mem, &act, &mut |policy, _| {
        policy.blocks_inline(kind, nonce.as_deref(), is_parsers, &mut digest)
    })
    .is_some()
}

/// The window that says what policies a node of the document has: that which shows it, or else the one that runs.
fn within<R>(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
    run: impl FnOnce(&mut Interpreter<'_>, &mut Mem) -> R,
) -> R {
    let shown = window::showing(mem, document).and(node::realm_of(mem, document));
    match shown.filter(|realm| *realm != interpreter.realm) {
        Some(realm) => frames::within(interpreter, mem, realm, run),
        None => run(interpreter, mem),
    }
}

/// The element has these attributes from its parser, or a script gave it this one: the handlers and the declarations among them are judged.
/// A handler in a document that no window shows Chrome 159 judges where it is about to run: `blocks_late`.
pub fn attributes(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    only: Option<QName>,
) {
    if !mem.get(r).is_a(Kind::Element) {
        return;
    }
    let document = mem.get(r).owner();
    let is_shown = window::showing(mem, document).is_some();
    within(interpreter, mem, document, |interpreter, mem| {
        if is_shown && has_none(interpreter, mem) {
            return;
        }
        let style = QName::plain(interpreter.store.name("style"));
        let all = Attributes::all(mem, node::attributes(mem, r));
        let all = all.filter(|(name, _)| only.is_none_or(|only| *name == only));
        for (name, value) in all.collect::<Vec<_>>() {
            let kind = match name {
                _ if name == style => Inline::StyleAttribute,
                _ if handler::is_name(interpreter, name) => Inline::ScriptAttribute,
                _ => continue,
            };
            let said = match kind {
                Inline::ScriptAttribute if !is_shown => Some(Value::HOLE),
                _ => blocks_inline(interpreter, mem, (r, false), kind, value).then_some(value),
            };
            node::refuse(mem, r, name.local(), said);
        }
    });
}

/// Whether a policy refuses the handler in this attribute of the target, of which none was asked before.
pub fn blocks_late(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    target: Ref<Object>,
    name: Name,
    value: Value,
) -> bool {
    let of = mem.get(target);
    let is_element = of.is_node() && of.is_a(Kind::Element);
    if !is_element || !node::is_refused(mem, target, name, Value::HOLE) {
        return false;
    }
    let kind = Inline::ScriptAttribute;
    let is_blocked = blocks_inline(interpreter, mem, (target, false), kind, value);
    node::refuse(mem, target, name, is_blocked.then_some(value));
    is_blocked
}

/// HTML §4.2.6 "update a style block", step 6: whether a policy refuses what the element holds, which it then keeps as no sheet.
pub fn blocks_style(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    by_parser: bool,
) -> bool {
    if has_none(interpreter, mem) {
        return false;
    }
    let Ok(text) = script::child_text(interpreter.store, mem, r) else {
        return false;
    };
    let is_blocked = text::len(interpreter.store, mem, text) > 0
        && blocks_inline(interpreter, mem, (r, by_parser), Inline::Style, text);
    node::refuse(mem, r, Name::EMPTY, is_blocked.then_some(Value::TRUE));
    is_blocked
}

/// HTML §4.2.3 "set the frozen base URL", step 3, of a base element of the window's document. The first that names an address counts.
pub fn base(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    let document = mem.get(r).owner();
    let is_one = mem.get(r).name() == QName::html(Name::BASE);
    if !is_one || document != window::document(interpreter, mem) || has_none(interpreter, mem) {
        return;
    }
    let href = QName::plain(interpreter.store.name("href"));
    let next = |at: &Ref<Node>| Some(node::after(mem, document, *at)?.0);
    let mut all = std::iter::successors(Some(document), next);
    let names = |at: &Ref<Node>| {
        mem.get(*at).name() == QName::html(Name::BASE) && attributes::get(mem, *at, href).is_some()
    };
    if all.find(names) != Some(r) {
        return;
    }
    let value = attributes::get(mem, r, href).expect("it names one");
    let own = address::fallback(interpreter, mem, document);
    let found = address::resolve_with(interpreter, mem, (own, Encoding::UTF_8), value);
    if let Resolved::Is(found) = found {
        let is_blocked = blocks_address(interpreter, mem, "base-uri", found);
        node::refuse(mem, r, href.local(), is_blocked.then_some(value));
    }
}

/// An element came into the window's document: a base element, and HTML §3.2.3 "whenever an element including HTMLOrSVGElement becomes
/// browsing-context connected", its nonce, where a header states a policy.
pub fn enters(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) {
    if !mem.get(r).is_a(Kind::Element) || has_none(interpreter, mem) {
        return;
    }
    base(interpreter, mem, r);
    let all = list(mem, window::window(interpreter, mem));
    if all.iter(mem).any(|v| mem.get(at(v)).is_meta == 0) {
        html_element::hide_nonce(interpreter, mem, r);
    }
}

/// The nonce of an element that §6.7.3.1 "Is element nonceable?" finds one: HTML §3.2.3 "[[CryptographicNonce]]".
pub fn nonce_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
) -> Option<Value> {
    let nonce = html_element::nonce(interpreter, mem, element)?;
    let store: &Store = interpreter.store;
    if script::is_script(mem, element) {
        if node::has_twice(mem, element) {
            return None;
        }
        let is_hanging = |text: String| {
            let text = text.to_ascii_lowercase();
            ["<link", "<script", "<style"]
                .iter()
                .any(|of| text.contains(of))
        };
        let all = node::attributes(mem, element);
        let mut all = Attributes::all(mem, all);
        let is_one = |(name, value): (QName, Value)| {
            is_hanging(store.text(name.qualified(store)).to_string())
                || is_hanging(text::whole(store, mem, value).to_string())
        };
        if all.any(is_one) {
            return None;
        }
    }
    Some(nonce)
}

/// §4.2.4 "Should navigation request of type be blocked by Content Security Policy?" of a `javascript:` address. `element`: the container
/// that it is for, or none.
pub fn blocks_navigation(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
    address: Value,
) -> bool {
    let of = (element, false);
    blocks_inline(interpreter, mem, of, Inline::Navigation, address)
}

/// §6.3.1.1 "Is base allowed for document?" and §6.4.1.1 "form-action Pre-Navigation Check": whether the directive refuses the address.
pub fn blocks_address(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    directive: &'static str,
    address: Value,
) -> bool {
    if has_none(interpreter, mem) {
        return false;
    }
    let whole = text::whole(interpreter.store, mem, address).to_string();
    let Some(url) = Url::parse(&whole, None) else {
        return false;
    };
    let act = Act {
        directive,
        resource: stripped(&whole),
        element: Ref::NONE,
        source: None,
        sink: None,
    };
    let refused = judge(interpreter, mem, &act, &mut |policy, own| {
        policy.blocks_address(directive, &url, own, 0)
    });
    if refused.is_some() && text::has_parts(interpreter.store, mem, address) {
        Assumed::Policy.mark(mem, interpreter.path);
    }
    refused.is_some()
}

/// The directives of Trusted Types.
const SINKS: &str = "require-trusted-types-for";
const TYPES: &str = "trusted-types";

/// Trusted Types §4.2.3 "Does sink type require trusted types?", the policies that only report among them.
pub fn requires_types(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    !has_none(interpreter, mem)
        && all(interpreter, mem)
            .iter()
            .any(|(_, parsed)| parsed.requires_types())
}

/// Trusted Types §4.2.4 "Should sink type mismatch violation be blocked by Content Security Policy?"
pub fn blocks_sink(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    sink: &str,
    source: Value,
) -> bool {
    let mut source = text::whole(interpreter.store, mem, source);
    if sink == "Function" {
        let text = source.to_string();
        let heads = ["function", "async function", "function*", "async function*"];
        let is_head = |head: &&&str| text.starts_with(&format!("({head} anonymous("));
        if let Some(head) = heads.iter().find(is_head) {
            // The parenthesis before it stays, as in Chrome 159.
            source = text["(".len() + head.len() + " anonymous".len()..].into();
        }
    }
    let act = Act {
        directive: SINKS,
        resource: "trusted-types-sink".to_owned(),
        element: Ref::NONE,
        source: Some(source),
        sink: Some(sink.to_owned()),
    };
    let blocks = judge(interpreter, mem, &act, &mut |policy, _| {
        policy.requires_types()
    });
    blocks.is_some()
}

/// What `trusted-types` says of the name of a policy.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Named {
    Allowed,
    Refused,
    /// There is one of the name.
    Again,
}

/// Trusted Types §4.2.5 "Should Trusted Type policy creation be blocked by Content Security Policy?" `is_known`: there is a policy of the
/// name.
pub fn blocks_type_policy(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    name: &str,
    is_known: bool,
) -> Named {
    let mut named = Named::Allowed;
    let act = Act {
        directive: TYPES,
        resource: "trusted-types-policy".to_owned(),
        element: Ref::NONE,
        source: Some(name.into()),
        sink: None,
    };
    let blocks = judge(interpreter, mem, &act, &mut |policy, _| {
        let Some(allowed) = policy.type_names() else {
            return false;
        };
        let is = match is_known && !allowed.duplicates {
            true => Named::Again,
            false if allowed.any || allowed.names.contains(&name) => Named::Allowed,
            false => Named::Refused,
        };
        if is != Named::Allowed && named == Named::Allowed {
            named = is;
        }
        is != Named::Allowed
    });
    blocks.map_or(Named::Allowed, |_| named)
}

/// The names of the policies that the window's factory made.
pub fn type_policies(interpreter: &Interpreter<'_>, mem: &Mem) -> Vec<String> {
    let container = mem.get(window::window(interpreter, mem)).container;
    let all = container.some().map(|of| *mem.get(of).types);
    let all = all.unwrap_or_default();
    let name = |v| text::whole(interpreter.store, mem, v).to_string();
    all.iter(mem).map(name).collect()
}

/// Its "default policy", or null.
pub fn default_types(interpreter: &Interpreter<'_>, mem: &Mem) -> Value {
    let container = mem.get(window::window(interpreter, mem)).container;
    match container.some().map(|of| mem.get(of).default_types) {
        None | Some(Value::HOLE) => Value::NULL,
        Some(policy) => policy,
    }
}

pub fn keep_type_policy(interpreter: &Interpreter<'_>, mem: &mut Mem, name: Value, policy: Value) {
    let container = container(interpreter, mem);
    let names = std::mem::take(&mut mem.edit(container).types).push(mem, name);
    mem.edit(container).types = names;
    if *"default" == text::whole(interpreter.store, mem, name).to_string() {
        mem.edit(container).default_types = policy;
    }
}

/// §4.4.1 "EnsureCSPDoesNotBlockStringCompilation" of a text: the directive that blocks it.
pub fn blocks_eval(interpreter: &Interpreter<'_>, mem: &mut Mem, source: Value) -> Option<String> {
    if has_none(interpreter, mem) {
        return None;
    }
    let source = text::whole(interpreter.store, mem, source);
    let has_types = |(r, parsed): &(Ref<Policy>, Arc<Parsed>)| {
        mem.get(*r).is_enforced != 0 && parsed.requires_types()
    };
    let has_types = all(interpreter, mem).iter().any(has_types);
    let act = Act {
        directive: "script-src",
        resource: "eval".to_owned(),
        element: Ref::NONE,
        source: Some(source.clone()),
        sink: None,
    };
    judge(interpreter, mem, &act, &mut |policy, _| {
        policy.blocks_eval(has_types)
    })
}

/// §4.5.1 "EnsureCSPDoesNotBlockWasmByteCompilation": the directive that blocks it.
pub fn blocks_wasm(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Option<String> {
    if has_none(interpreter, mem) {
        return None;
    }
    let act = Act {
        directive: "script-src",
        resource: "wasm-eval".to_owned(),
        element: Ref::NONE,
        source: None,
        sink: None,
    };
    judge(interpreter, mem, &act, &mut |policy, _| {
        policy.blocks_wasm()
    })
}

/// `Tables::may_compile`: §4.4.1 "EnsureCSPDoesNotBlockStringCompilation" and §4.5.1.
///
/// In Chrome 159 the text of `Function` is judged as one, whatever its parts were.
pub fn may_compile(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const JUDGED: i32 = 1;
    let given = s.frame[A];
    let by = s.at(B);
    if by == Value::int(Compiles::Wasm as i32) {
        let directive = blocks_wasm(s.interpreter, s.mem);
        let said = directive.map(|of| text::of_str(s.mem, &of));
        return Next::Return(said.unwrap_or(Value::UNDEFINED));
    }
    let is_trusted = trusted_types::data(s.mem, s.at(C), trusted_types::Kind::Script).is_some();
    if !is_trusted && requires_types(s.interpreter, s.mem) {
        if s.stage() == 0 {
            let sink = match by == Value::int(Compiles::Eval as i32) {
                true => "eval",
                false => "Function",
            };
            return trusted_types::ask(s, given, trusted_types::Kind::Script, sink, GOT, JUDGED);
        }
        let got = s.at(GOT);
        let is_same = text::is_text(got) && {
            let of = |v| text::whole(s.interpreter.store, s.mem, v);
            of(got) == of(given)
        };
        if !is_same {
            let why = "Evaluating a string as JavaScript violates this document's Trusted Type assignment requirements.";
            return s.error(Intrinsic::EvalErrorPrototype, why);
        }
    }
    let Some(directive) = blocks_eval(s.interpreter, s.mem, given) else {
        return Next::Return(given);
    };
    let why = format!(
        "Evaluating a string as JavaScript violates the following Content Security Policy directive because 'unsafe-eval' is not an allowed \
         source of script: {directive}\".\n"
    );
    s.error(Intrinsic::EvalErrorPrototype, &why)
}
