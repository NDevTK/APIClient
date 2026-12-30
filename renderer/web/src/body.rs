//! Fetch §5.2 BodyInit unions, §5.3 Body mixin and §5.5 Response class.
//!
//! The bytes of a body are a text whose units are the bytes, so that what an unknown had a part in still says so.
//!

//! The text of a reply is a source as `location.hash` is: who runs the page is asked for it as the first script reads it.
//!
//! Residual: a reply that is read as bytes, as a blob, as a form or as a stream is what came on the visit and no source. The diff that has a
//! source of bytes makes it one; it shows as a page that reads its data by `arrayBuffer()` and has no path for other data.

use crate::address::{self, Resolved};
use crate::blob;
use crate::caches::does::Head;
use crate::coming::{self, Coming, Whole};
use crate::encoding;
use crate::fetch;
use crate::form_data;
use crate::given::{Given, GivenText};
use crate::headers::{self, Guard, Headers};
use crate::member::{Built, NEW, does, next_type_error, steps, type_error, web};
use crate::platform;
use crate::request::{Filter, Reply, Request};
use crate::search_params;
use crate::service_workers::acts;
use crate::streams::body as stream;
use crate::tasks;
use crate::url_record;
use crate::window;
use ::encoding::{Decoder, Encoding};
use mime_sniff::MimeType;
use renderer_base::Text;
use renderer_content::code::Compare;
use renderer_heap::{List, Mem, Record, Ref, Value, record};
use renderer_html::encoding::{self as sniffed, Kind};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::spot;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{self, Question};

record! {
    pub struct Response = 56 {
        /// The number of a `Filter`.
                kind: u16,
        pub status: u32,
        url: Value,
                pub status_text: Value,
        headers: Ref<Headers>,
        /// The object that stands for the headers, once a script asked for it.
        headers_object: Value,
                /// Null, the bytes, what comes of them (`coming`), or a ReadableStream, once a script asked for it or made it.
        pub body: Value,
        redirected: u32,
        /// 1 once its body was read.
        is_used: u32,
        /// Of what came over the network for a script: the name of the source that its text is.
        source: Value,
        /// That text once it was read, and until then a hole.
        text: Value,
        /// What came of its body while a page had it, or none where all was there.
        pub coming: Ref<Coming>,
        /// The status as a script reads it: a hole until then where that is another source, by `status_of`.
        status_read: Value,
        /// The number that who runs the page has the request by that it answers, and that of the entry of a cache that it is: 0 for none.
        pub by_request: u32,
        pub by_entry: u32,
        /// The row of `load_timing` of the request that brought it, of one that is the document of a frame, or none.
        pub load: Ref<Row>,
        /// `service_workers::acts::row_of` of the registration that serves the document that it is, or a hole.
        pub served: Value,
    }
}

const FILTERS: [Filter; 6] = [
    Filter::Basic,
    Filter::Cors,
    Filter::Default,
    Filter::Error,
    Filter::Opaque,
    Filter::OpaqueRedirect,
];

const KINDS: [&str; 6] = [
    "basic",
    "cors",
    "default",
    "error",
    "opaque",
    "opaqueredirect",
];

/// "UTF-8 encode" as the bytes of a body.
pub fn encoded(store: &Store, mem: &mut Mem, v: Value) -> Value {
    let whole = text::whole(store, mem, v);
    if whole.units().all(|unit| unit < 0x80) {
        return v;
    }
    text::of_latin1(mem, whole.to_string().as_bytes())
}

/// The same in the encoding of a form: HTML §4.10.22.7 Multipart form data has a character that it lacks as a reference.
pub fn encoded_in(store: &Store, mem: &mut Mem, v: Value, encoding: Encoding) -> Value {
    let whole = text::whole(store, mem, v);
    if encoding == Encoding::UTF_8 || whole.units().all(|unit| unit < 0x80) {
        return encoded(store, mem, v);
    }
    text::of_latin1(mem, &::encoding::encoded(encoding, &whole.to_string()))
}

pub fn bytes(store: &Store, mem: &Mem, body: Value) -> Vec<u8> {
    match text::whole(store, mem, body) {
        Text::Latin1(bytes) => bytes.to_vec(),
        Text::Units(units) => {
            let byte = |unit: &u16| u8::try_from(*unit).expect("a unit of a body is a byte");
            units.iter().map(byte).collect()
        }
    }
}

/// "UTF-8 decode" of a body.
pub fn decoded(store: &Store, mem: &mut Mem, body: Value) -> Value {
    let bytes = bytes(store, mem, body);
    let of = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    spells(store, mem, body, of, Encoding::UTF_8)
}

/// Encoding §6 "decode" of a body, with this encoding where no mark names another.
pub fn decoded_as(store: &Store, mem: &mut Mem, body: Value, fallback: Encoding) -> Value {
    let bytes = bytes(store, mem, body);
    let (of, mark) = Encoding::of_mark(&bytes).unwrap_or((fallback, 0));
    spells(store, mem, body, &bytes[mark..], of)
}

/// "UTF-8 decode without BOM".
pub fn spelled(store: &Store, mem: &mut Mem, body: Value) -> Value {
    let bytes = bytes(store, mem, body);
    spells(store, mem, body, &bytes, Encoding::UTF_8)
}

/// The text of a script as its reply alone says it, one without a charset in UTF-8, for who reads it before the page has it: what it is to the
/// page is found as it comes there.
pub fn ahead(reply: &Reply, is_module: bool) -> Text {
    let charset = || {
        let kind = MimeType::parse(&reply.kind_of_content())?;
        Encoding::of_label(kind.parameter("charset")?)
    };
    let of = match is_module {
        true => Encoding::UTF_8,
        false => charset().unwrap_or(Encoding::UTF_8),
    };
    let (of, mark) = match Encoding::of_mark(&reply.body) {
        Some((marked, mark)) if !is_module || marked == Encoding::UTF_8 => (marked, mark),
        _ => (of, 0),
    };
    if mark == 0 && reply.body.is_ascii() && encoding::keeps_ascii(of) {
        return Text::Latin1(reply.body.clone());
    }
    let mut units = Vec::with_capacity(reply.body.len());
    Decoder::new(of).decode(&reply.body[mark..], true, &mut units);
    Text::from_units(&units)
}

/// The text that these bytes of a body spell, which is the body itself where all of it is of ASCII.
fn spells(store: &Store, mem: &mut Mem, body: Value, bytes: &[u8], of: Encoding) -> Value {
    let is_whole = bytes.len() as u32 == text::len(store, mem, body);
    if is_whole && bytes.is_ascii() && encoding::keeps_ascii(of) {
        return body;
    }
    let mut units = Vec::with_capacity(bytes.len());
    Decoder::new(of).decode(bytes, true, &mut units);
    match body.as_name() {
        Some(_) => Value::name(store.intern(Text::from_units(&units)).0),
        None => text::of_units(mem, &units),
    }
}

impl Response {
    /// "Type".
    pub fn filter(&self) -> Filter {
        FILTERS[usize::from(self.kind)]
    }

    pub fn is_redirected(&self) -> bool {
        self.redirected != 0
    }
}

/// What came over the network, as `request::answer` takes it. Its body is a name of the store, so that all paths which it came to share the
/// bytes, and the text that they spell.
pub fn reply(interpreter: &Interpreter<'_>, mem: &mut Mem, reply: &Reply) -> Value {
    let store = interpreter.store;
    let mut all = Vec::new();
    for (name, value) in &reply.headers {
        all.push((Value::name(store.name(name).0), text::of_str(mem, value)));
    }
    let headers = Headers::of_pairs(store, mem, all.into_iter());
    let (url, status_text) = (
        text::of_str(mem, &reply.url),
        text::of_str(mem, &reply.status_text),
    );
    let body = Text::Latin1(reply.body.clone());
    let body = Value::name(store.intern(body).0);
    let served = reply.served.as_deref();
    let served = served.map_or(Value::HOLE, |of| acts::row_of(mem, of));
    let (r, new) = mem.make::<Response>(0);
    new.served = served;
    (new.kind, new.status) = (reply.kind as u16, reply.status.into());
    (new.url, new.status_text, new.body) = (url, status_text, body);
    (new.headers, new.headers_object) = (headers, Value::HOLE);
    (new.source, new.text) = (Value::HOLE, Value::HOLE);
    let is_asked = reply.is_made || reply.status >= 400;
    new.status_read = match is_asked {
        true => Value::HOLE,
        false => Value::int(reply.status.into()),
    };
    new.redirected = reply.redirected.into();
    value(r)
}

/// The reply to a request is for a script to read.
pub fn is_for_scripts(store: &Store, mem: &mut Mem, r: Ref<Response>, to: Ref<Request>) {
    let of = mem.get(to);
    let spelled = [of.method, of.address].map(|v| text::whole(store, mem, v).to_string());
    let source = store.name(&format!("reply {} to {}", of.id, spelled.join(" ")));
    let by_request = of.number;
    let headers = mem.get(r).headers;
    mem.edit(headers).reply = Value::name(source.0);
    let of = mem.edit(r);
    (of.source, of.by_request) = (Value::name(source.0), by_request);
}

/// The status of a reply for a script. One that is none of a success, or of a reply that nobody sent, is a source as the text is: another
/// status says of what comes with it that nobody has it. Read into the first own cell, with this stage behind it.
pub fn status_of(s: &mut Step<'_, '_>, r: Ref<Response>, read: i32) -> Result<Value, Next> {
    let (of, store) = (s.mem.get(r), s.interpreter.store);
    if of.status_read != Value::HOLE {
        return Ok(of.status_read);
    }
    let (source, status) = (of.source, of.status);
    if !s.interpreter.asks_sources || source == Value::HOLE {
        return Ok(Value::int(status as i32));
    }
    if s.stage() == read {
        let text = s.at(OWN);
        let status = spot::number_in(store, s.mem, text);
        // RFC 9110 §15 Status Codes: from 100 to 599, and those below 200 end no exchange.
        unknown::lies(s.mem, status, 200.0, 599.0);
        s.mem.edit(r).status_read = status;
        return Ok(status);
    }
    let of = text::whole(store, s.mem, source).to_string();
    let source = Value::name(store.name(&format!("status of {of}")).0);
    let status = Value::name(store.name(&status.to_string()).0);
    Err(s.run(Machine::ReadSource, [source, status], OWN, read))
}

/// Has a machine read the text that this body of a reply spells into the cell where it is a source that no script has read yet: `was_read`
/// takes it from there.
pub fn asks(
    s: &mut Step<'_, '_>,
    r: Ref<Response>,
    body: Value,
    into: usize,
    then: i32,
) -> Option<Next> {
    let of = s.mem.get(r);
    let source = of.source;
    if !s.interpreter.asks_sources || source == Value::HOLE || of.text != Value::HOLE {
        return None;
    }
    // Residual: once a script asked for the stream of it, the bytes of that are read.
    if body.as_object().is_some() {
        return None;
    }
    let example = match coming::whole(s.interpreter.store, s.mem, body) {
        Whole::Is(Value::NULL) => Value::name(Name::EMPTY.0),
        Whole::Is(body) => decoded(s.interpreter.store, s.mem, body),
        Whole::Failed | Whole::Aborted(_) => return None,
    };
    Some(s.run(Machine::ReadSource, [source, example], into, then))
}

pub fn was_read(mem: &mut Mem, r: Ref<Response>, text: Value) {
    mem.edit(r).text = text;
}

/// The text of a reply that was read as a source.
pub fn read_text(mem: &Mem, r: Ref<Response>) -> Option<Value> {
    Some(mem.get(r).text).filter(|text| *text != Value::HOLE)
}

pub fn of(v: Value) -> Ref<Response> {
    v.as_handle::<{ tag::STATE }, _>().expect("a response")
}

/// Another response that says the same, with this body.
pub fn copy(mem: &mut Mem, r: Ref<Response>, body: Value) -> Ref<Response> {
    let of = mem.get(r);
    let (kind, status, url, status_text) = (of.kind, of.status, of.url, of.status_text);
    let (headers, redirected, status_read) = (of.headers, of.redirected, of.status_read);
    let (by_request, by_entry) = (of.by_request, of.by_entry);
    let headers = Headers::copy(mem, headers);
    let (r, new) = mem.make::<Response>(0);
    new.served = Value::HOLE;
    (new.kind, new.status, new.url, new.status_text) = (kind, status, url, status_text);
    (new.headers, new.redirected, new.body) = (headers, redirected, body);
    (new.headers_object, new.status_read) = (Value::HOLE, status_read);
    (new.by_request, new.by_entry) = (by_request, by_entry);
    r
}

/// All of it but its body, as a cache keeps it.
pub fn head(store: &Store, mem: &Mem, r: Ref<Response>) -> Head {
    let of = mem.get(r);
    let text = |v| text::whole(store, mem, v).to_string();
    Head {
        kind: FILTERS[usize::from(of.kind)],
        address: text(of.url),
        redirected: of.redirected != 0,
        status: u16::try_from(of.status).expect("a status has three digits"),
        status_text: text(of.status_text),
        headers: Headers::all(store, mem, of.headers),
    }
}

/// Its bytes, or null for none, where all of them came and no script has a stream of them.
pub fn bytes_of(store: &Store, mem: &mut Mem, r: Ref<Response>) -> Value {
    let body = mem.get(r).body;
    match coming::whole(store, mem, body) {
        Whole::Is(bytes) => bytes,
        Whole::Failed | Whole::Aborted(_) => Value::NULL,
    }
}

/// The response as a value, if it is one.
fn of_value(mem: &Mem, v: Value) -> Option<Ref<Response>> {
    let r = v.as_handle::<{ tag::STATE }, Response>()?;
    (mem.kind_of(r) == Response::KIND).then_some(r)
}

/// The head of a reply came to a request of a script, whose body comes behind it.
pub fn begins(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    head: &Reply,
    to: Ref<Request>,
) -> Value {
    let made = reply(interpreter, mem, head);
    let r = of(made);
    is_for_scripts(interpreter.store, mem, r, to);
    filtered(mem, r);
    if mem.get(r).kind < Filter::Opaque as u16 {
        let of = mem.get(r).headers;
        let kept = Headers::get(interpreter.store, mem, of, "cache-control");
        let kept = kept.map(|kept| text::whole(interpreter.store, mem, kept).to_string());
        let is_word = |word: &str| word.trim().eq_ignore_ascii_case("no-store");
        let is_stored = !kept.is_some_and(|kept| kept.split(',').any(is_word));
        let body = coming::begin(interpreter, mem, to, is_stored);
        mem.edit(to).coming = body;
        let of = mem.edit(r);
        (of.body, of.coming) = (coming::value(body), body);
    }
    made
}

/// Its URL without the fragment.
pub fn address(store: &Store, mem: &mut Mem, r: Ref<Response>) -> Value {
    let url = mem.get(r).url;
    without_fragment(store, mem, url)
}

pub fn without_fragment(store: &Store, mem: &mut Mem, url: Value) -> Value {
    let units = text::units(store, mem, url);
    let end = units.iter().position(|unit| *unit == u16::from(b'#'));
    end.map_or(url, |end| text::cut(store, mem, url, 0, end as u32))
}

pub fn headers(mem: &Mem, r: Ref<Response>) -> Ref<Headers> {
    mem.get(r).headers
}

fn value(r: Ref<Response>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

/// Its URL, status and body.
pub fn parts(mem: &Mem, r: Ref<Response>) -> (Value, u16, Value) {
    let of = mem.get(r);
    let status = u16::try_from(of.status).expect("a status has three digits");
    (of.url, status, of.body)
}

/// Its Content-Type, if it has one.
pub fn kind(store: &Store, mem: &mut Mem, r: Ref<Response>) -> Option<String> {
    let kind = Headers::get(store, mem, mem.get(r).headers, "content-type")?;
    Some(text::whole(store, mem, kind).to_string())
}

/// The charset of its Content-Type.
fn charset(store: &Store, mem: &mut Mem, r: Ref<Response>) -> Option<Encoding> {
    let kind = MimeType::parse(&kind(store, mem, r)?)?;
    Encoding::of_label(kind.parameter("charset")?)
}

/// The text of what came, and the encoding that it is in: see `renderer_html::encoding`. `around`: that of who asked, where it counts.
pub fn text_of(
    store: &Store,
    mem: &mut Mem,
    r: Ref<Response>,
    kind: Kind,
    around: Option<Encoding>,
) -> (Value, Encoding) {
    let (body, header) = (bytes_of(store, mem, r), charset(store, mem, r));
    if body == Value::NULL {
        return (Value::name(Name::EMPTY.0), Encoding::UTF_8);
    }
    let bytes = bytes(store, mem, body);
    let (of, mark) = sniffed::of(&bytes, kind, header, around);
    (spells(store, mem, body, &bytes[mark..], of), of)
}

/// Where the document that came for a request to the address is: at that, whose text says what of it is unknown, or where a redirect
/// led, with the fragment that was asked for.
pub fn shown_address(store: &Store, mem: &mut Mem, r: Ref<Response>, asked: Value) -> Value {
    let (url, whole) = (mem.get(r).url, text::whole(store, mem, asked).to_string());
    let url = text::whole(store, mem, url).to_string();
    let (bare, fragment) = whole.split_at(whole.find('#').unwrap_or(whole.len()));
    if url.is_empty() || url == whole || url == bare {
        return asked;
    }
    let fragment = if url.contains('#') { "" } else { fragment };
    text::of_str(mem, &format!("{url}{fragment}"))
}

/// Whether a script or a sheet may be what came: Chrome 159 takes any status that is none of an error, where HTML §8.1.4.2 "fetch a
/// classic script" asks for an ok one.
pub fn is_taken(mem: &Mem, r: Ref<Response>) -> bool {
    mem.get(r).status < 400
}

/// §2.2.3 "ok status".
pub fn is_ok(mem: &Mem, r: Ref<Response>) -> bool {
    (200..300).contains(&mem.get(r).status)
}

/// Whether it is an "opaque filtered response", which makes what is of it CORS-cross-origin.
pub fn is_opaque(mem: &Mem, r: Ref<Response>) -> bool {
    mem.get(r).kind == Filter::Opaque as u16
}

/// §2.2.6 "filtered response" of what a page is given.
pub fn filtered(mem: &mut Mem, r: Ref<Response>) {
    if mem.get(r).kind < Filter::Opaque as u16 {
        return;
    }
    let headers = Headers::new(mem, Guard::Immutable, List::default());
    let empty = Value::name(Name::EMPTY.0);
    let of = mem.edit(r);
    (of.status, of.status_text) = (0, empty);
    // An "opaque-redirect filtered response" has its URL list.
    if of.kind == Filter::Opaque as u16 {
        of.url = empty;
    }
    of.status_read = Value::int(0);
    (of.headers, of.body, of.redirected) = (headers, Value::NULL, 0);
}

/// The response that a value is, if it is one.
pub fn response_of(interpreter: &Interpreter<'_>, mem: &Mem, v: Value) -> Option<Ref<Response>> {
    let r = v.as_object()?;
    platform::implements(interpreter.store, mem, r, Home::Response).then(|| response(mem, r))
}

/// The response that an object stands for.
pub fn response(mem: &Mem, r: Ref<Object>) -> Ref<Response> {
    of(platform::state(mem, r))
}

pub fn object(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Response>) -> Ref<Object> {
    platform::make(interpreter, mem, Home::Response, value(r))
}

/// The types of bodies that no text of the page names, by the numbers that `extract` gives.
const TYPES: [&str; 2] = [
    "application/x-www-form-urlencoded;charset=UTF-8",
    "text/html;charset=UTF-8",
];

/// §5.2 "extract" a body from what a BodyInit was converted to, or from what `prepare` made of it: its bytes, and its type if it
/// has one. A ReadableStream stays what it is.
pub fn extracted(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    v: Value,
) -> Result<(Value, Option<String>), Stop> {
    let store: &Store = interpreter.store;
    if text::is_text(v) {
        let kind = "text/plain;charset=UTF-8".to_owned();
        return Ok((encoded(store, mem, v), Some(kind)));
    }
    if let Some(row) = v.as_handle::<{ tag::STATE }, Row>() {
        let cells = *mem.get(row).cells;
        let [text, kind] = [0, 1].map(|i| cells.get(mem, i).expect("a text and its type"));
        let kind = TYPES[kind.as_int().expect("a number of a type") as usize];
        let text = url_record::text_of(store, mem, text);
        return Ok((encoded(store, mem, text), Some(kind.to_owned())));
    }
    if stream::is_stream(store, mem, v) {
        return Ok((v, None));
    }
    let r = v.as_object().expect("a BodyInit is a text or an object");
    if platform::interface_of(store, mem, r).is_none() {
        return Ok((encoding::units_of(store, mem, v), None));
    }
    if let Some(blob) = blob::of(store, mem, v) {
        let (bytes, kind) = (mem.get(blob).bytes, mem.get(blob).kind);
        let kind = text::whole(store, mem, kind).to_string();
        return Ok((bytes, Some(kind).filter(|kind| !kind.is_empty())));
    }
    if platform::implements(store, mem, r, Home::FormData) {
        const FULL: Stop = Stop::Gap("a form of more units than a text has");
        let (bytes, mark) =
            form_data::multipart(interpreter, mem, r, Encoding::UTF_8).map_err(|_| FULL)?;
        return Ok((bytes, Some(format!("multipart/form-data; boundary={mark}"))));
    }
    match search_params::known(store, mem, r) {
        Some(text) => Ok((encoded(store, mem, text), Some(TYPES[0].to_owned()))),
        None => Err(Stop::Gap(
            "a body of a class that is not built, or that asks",
        )),
    }
}

/// The same for a constructor, which takes no stream that somebody reads.
pub fn given(call: &mut Call<'_, '_>, v: Value) -> Result<(Value, Option<String>), Stop> {
    let extracted = extracted(call.interpreter, call.mem, v)?;
    if extracted.0.as_object().is_some() && !stream::is_free(call.mem, v) {
        let why = "Response body object should not be disturbed or locked";
        return Err(type_error(call, why));
    }
    Ok(extracted)
}

/// Puts what `extracted` takes into the cell: a body that takes work is written by a machine first.
pub fn prepare(s: &mut Step<'_, '_>, v: Value, into: usize, then: i32) -> Next {
    let store: &Store = s.interpreter.store;
    let home = v
        .as_object()
        .and_then(|r| platform::interface_of(store, s.mem, r));
    let writes = |home: Home| home.is(Home::Document) || home == Home::URLSearchParams;
    if home.is_some_and(writes) {
        return s.run(web(store).extract, [v], into, then);
    }
    s.give(into, v, then)
}

/// The text of a URLSearchParams or a Document in `A`, in a `Row` with the number of its type.
pub fn extract(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const LISTED: i32 = 1;
    const WRITTEN: i32 = 2;
    const DOCUMENT: i32 = 3;
    let (store, given) = (s.interpreter.store, s.object(A));
    let number = match s.stage() {
        0 => {
            let home = platform::interface_of(store, s.mem, given);
            if home != Some(Home::URLSearchParams) {
                let given = [Value::HOLE, Value::object(given)];
                return s.run(web(store).serialize, given, GOT, DOCUMENT);
            }
            return match search_params::ready(store, s.mem, given) {
                Some((machine, given)) => s.run(machine, [given], GOT, LISTED),
                None => s.to(LISTED),
            };
        }
        LISTED => {
            let row = search_params::row(s.mem, given);
            return s.run(web(store).write_form, [row], GOT, WRITTEN);
        }
        WRITTEN => 0,
        _ => 1,
    };
    let made = List::default().extend(s.mem, [s.at(GOT), Value::int(number)]);
    Next::Return(Row::value(Row::of(s.mem, made)))
}

/// Whose body it is.
#[derive(Clone, Copy)]
pub enum Whose {
    Request(Ref<Request>),
    Response(Ref<Response>),
}

impl Whose {
    fn of(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Object>) -> Whose {
        match fetch::is_request(interpreter, mem, r) {
            Some(r) => Whose::Request(r),
            None => Whose::Response(self::of(platform::state(mem, r))),
        }
    }

    pub fn body(self, mem: &Mem) -> Value {
        match self {
            Whose::Request(r) => mem.get(r).body,
            Whose::Response(r) => mem.get(r).body,
        }
    }

    /// Its Content-Type, or an empty text.
    fn kind(self, store: &Store, mem: &mut Mem) -> Value {
        let headers = match self {
            Whose::Request(r) => mem.get(r).headers,
            Whose::Response(r) => mem.get(r).headers,
        };
        let kind = Headers::get(store, mem, headers, "content-type");
        kind.unwrap_or(Value::name(Name::EMPTY.0))
    }

    fn is_used(self, mem: &Mem) -> bool {
        let used = match self {
            Whose::Request(r) => mem.get(r).is_used != 0,
            Whose::Response(r) => mem.get(r).is_used != 0,
        };
        used || self
            .stream(mem)
            .is_some_and(|of| stream::is_disturbed(mem, of))
    }

    /// Whether nobody else can have its body: it is used, or a stream that is locked.
    pub fn is_taken(self, mem: &Mem) -> bool {
        self.body(mem) != Value::NULL && self.is_used(mem) || self.is_locked(mem)
    }

    pub fn is_locked(self, mem: &Mem) -> bool {
        let stream = self.stream(mem);
        stream.is_some_and(|of| stream::is_locked(mem, of))
    }

    /// The reason of the signal that ended the reply while its body came, or before it was read.
    fn reason(self, mem: &Mem) -> Option<Value> {
        match self {
            Whose::Request(_) => None,
            Whose::Response(r) => coming::reason(mem, mem.get(r).coming.some()?),
        }
    }

    /// Its body, if that is a stream.
    fn stream(self, mem: &Mem) -> Option<Value> {
        Some(self.body(mem)).filter(|body| body.as_object().is_some())
    }

    fn set_body(self, mem: &mut Mem, body: Value) {
        match self {
            Whose::Request(r) => mem.edit(r).body = body,
            Whose::Response(r) => mem.edit(r).body = body,
        }
    }

    pub fn uses(self, mem: &mut Mem) {
        match self {
            Whose::Request(r) => mem.edit(r).is_used = 1,
            Whose::Response(r) => mem.edit(r).is_used = 1,
        }
    }
}

/// In the number of how a body is read: it is a text already, and no bytes.
const IS_READ: i32 = 1 << 3;

pub const TEXT: i32 = 0;
const JSON: i32 = 1;
pub const BUFFER: i32 = 2;
pub const BYTES: i32 = 3;
const BLOB: i32 = 4;
const FORM: i32 = 5;
/// A module of WebAssembly: in the place of the type stands what `wasm::compiles` is given behind the bytes.
const MODULE: i32 = 6;

fn rejected(s: &mut Step<'_, '_>, reason: Value) -> Value {
    let promise = s.interpreter.new_promise(s.mem);
    s.interpreter.reject(s.mem, promise, reason);
    promise
}

/// §5.3 "consume body" of the body that `this` has.
fn consume(s: &mut Step<'_, '_>, how: i32) -> Next {
    let whose = Whose::of(s.interpreter, s.mem, s.this_node());
    let kind = whose.kind(s.interpreter.store, s.mem);
    let promise = s.interpreter.new_promise(s.mem);
    consume_of(s, whose, how, kind, promise)
}

/// Has `wasm::compiles` settle the promise with the module that the body of a response is, once all of that is there.
pub fn compiles(s: &mut Step<'_, '_>, r: Ref<Response>, promise: Value, with: Value) -> Next {
    consume_of(s, Whose::Response(r), MODULE, with, promise)
}

/// A promise, and the task that settles it once all of the body is there.
fn consume_of(s: &mut Step<'_, '_>, whose: Whose, how: i32, kind: Value, promise: Value) -> Next {
    let mut body = whose.body(s.mem);
    // The text of a reply is a source, which the task reads.
    let mut text = match whose {
        Whose::Response(r) if matches!(how, TEXT | JSON) => Some(value(r)),
        _ => None,
    };
    if body != Value::NULL {
        if whose.is_used(s.mem) {
            return next_type_error(s, "body stream already read");
        }
        if let Some(stream) = whose.stream(s.mem) {
            if stream::is_locked(s.mem, stream) {
                return next_type_error(s, "body stream is locked");
            }
            if let Some(reason) = whose.reason(s.mem) {
                return Next::Return(rejected(s, reason));
            }
            text = None;
            match stream::take(s, stream) {
                Some(bytes) => body = bytes,
                None => return stream::reads(s, stream, how, kind, promise),
            }
        }
        if let Some(reason) = whose.reason(s.mem) {
            return Next::Return(rejected(s, reason));
        }
        whose.uses(s.mem);
    }
    let consumed = web(s.interpreter.store).consumed;
    // The response has a stream in place of it by then if a script asks for one.
    let (given, kind) = text.map_or((body, kind), |response| (response, body));
    let given = [promise, given, Value::int(how), kind];
    coming::then(s.interpreter, s.mem, body, consumed, given);
    Next::Return(promise)
}

/// The getter of `body`: a stream of the bytes from now on.
fn body_of(s: &mut Step<'_, '_>) -> Next {
    let whose = Whose::of(s.interpreter, s.mem, s.this_node());
    let body = whose.body(s.mem);
    if body == Value::NULL || body.as_object().is_some() {
        return Next::Return(body);
    }
    let is_used = whose.is_used(s.mem);
    let stream = stream::of_bytes(s, body, is_used);
    whose.set_body(s.mem, stream);
    Next::Return(stream)
}

/// The body of a clone and what the body it is of becomes, or why there is none: §5.3 "clone a body".
pub fn cloned(s: &mut Step<'_, '_>, body: Value) -> [Value; 2] {
    let is_stream = body.as_object().is_some();
    let body = match is_stream.then(|| stream::take(s, body)) {
        Some(None) => return stream::tee(s, body),
        Some(Some(bytes)) => bytes,
        None => body,
    };
    if let Some(coming) = coming::of(s.mem, body) {
        coming::is_shared(s.mem, coming);
    }
    [body, body]
}

/// A promise of the bytes, read as `how` says, and the task that settles it. `kind`: their type.
pub fn reads(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    bytes: Value,
    how: i32,
    kind: Value,
) -> Value {
    let promise = interpreter.new_promise(mem);
    settles(interpreter, mem, promise, bytes, how, kind);
    promise
}

/// Queues that task for a promise.
pub fn settles(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    promise: Value,
    bytes: Value,
    how: i32,
    kind: Value,
) {
    let consumed = web(interpreter.store).consumed;
    let given = [promise, bytes, Value::int(how), kind];
    tasks::queue(interpreter, mem, consumed, given);
}

/// The task behind `reads`: the promise; the bytes or null, a body that came, or the reply whose text is asked for; what they are read as; and
/// their type, or the body of that reply.
pub fn consumed(s: &mut Step<'_, '_>) -> Next {
    const READ: i32 = 1;
    const THREW: i32 = 2;
    const SOURCE: i32 = 3;
    if s.stage() == SOURCE {
        let (r, text) = (of(s.at(B)), s.at(OWN));
        was_read(s.mem, r, text);
        return s.to(0);
    }
    if s.stage() == 0 {
        let (given, store) = (s.at(B), s.interpreter.store);
        let mut body = given;
        if let Some(r) = of_value(s.mem, given) {
            body = s.at(D);
            if let Some(next) = asks(s, r, body, OWN, SOURCE) {
                return next;
            }
            if let Some(text) = read_text(s.mem, r) {
                let how = s.at(C).as_int().expect("how a body is read");
                (s.frame[B], s.frame[C]) = (text, Value::int(how | IS_READ));
            } else {
                s.frame[B] = body;
            }
        }
        if let Some(coming) = coming::of(s.mem, body) {
            let error = match coming::whole(store, s.mem, body) {
                Whole::Is(bytes) => {
                    if s.at(B) == body {
                        s.frame[B] = bytes;
                    }
                    None
                }
                Whole::Failed => Some(s.interpreter.type_error(s.mem, "Failed to fetch")),
                Whole::Aborted(reason) => Some(reason),
            };
            coming::lets_go(s.mem, coming);
            if let Some(error) = error {
                let given = [s.at(A), error, Value::TRUE, Value::TRUE];
                return s.run_last(Machine::Settle, given);
            }
        }
    }
    let (promise, what) = match s.stage() {
        0 if s.at(C) == Value::int(MODULE) => {
            let machine = web(s.interpreter.store).compiles_wasm;
            return s.run_last(machine, [s.at(A), s.at(B), s.at(D)]);
        }
        0 if s.at(C) == Value::int(BLOB) => {
            let bytes = match s.at(B) {
                Value::NULL => Value::name(Name::EMPTY.0),
                body => body,
            };
            let kind = blob::kind_of(s.interpreter.store, s.mem, s.at(D));
            let own = [bytes, kind, Value::HOLE];
            let made = blob::make(s.interpreter, s.mem, own, 0.0);
            (s.at(A), Value::object(made))
        }
        0 if s.at(C) == Value::int(FORM) => {
            let store = s.interpreter.store;
            let bytes = match s.at(B) {
                Value::NULL => Vec::new(),
                body => bytes(store, s.mem, body),
            };
            s.work.charge(bytes.len() as u64);
            let kind = text::whole(store, s.mem, s.at(D)).to_string();
            let Some(made) = form_data::read(s.interpreter, s.mem, &bytes, &kind) else {
                let why = "Failed to fetch";
                let above = Intrinsic::TypeErrorPrototype;
                let error = s.interpreter.error(s.mem, above, why);
                let given = [s.at(A), error, Value::TRUE, Value::TRUE];
                return s.run_last(Machine::Settle, given);
            };
            (s.at(A), Value::object(made))
        }
        0 if matches!(s.at(C).as_int(), Some(BUFFER | BYTES)) => {
            let bytes = match s.at(B) {
                Value::NULL => Value::name(Name::EMPTY.0),
                body => body,
            };
            let count = text::len(s.interpreter.store, s.mem, bytes);
            s.work.charge(count.into());
            let made = if s.at(C) == Value::int(BUFFER) {
                encoding::buffer_of_text(s.interpreter, s.mem, bytes)
            } else {
                encoding::array_of_text(s.interpreter, s.mem, bytes)
            };
            (s.at(A), Value::object(made))
        }
        0 => {
            let body = s.at(B);
            let how = s.at(C).as_int().expect("how a body is read");
            let text = match body {
                Value::NULL => Value::name(Name::EMPTY.0),
                text if how & IS_READ != 0 => {
                    if how & !IS_READ != JSON {
                        return s
                            .run_last(Machine::Settle, [s.at(A), text, Value::FALSE, Value::TRUE]);
                    }
                    s.catch_at(THREW);
                    return s.run(Machine::ReadJson, [text], OWN, READ);
                }
                body => decoded(s.interpreter.store, s.mem, body),
            };
            s.work
                .charge(text::len(s.interpreter.store, s.mem, text).into());
            if how == JSON {
                if text::len(s.interpreter.store, s.mem, text) == 0 {
                    let why = "Unexpected end of input";
                    let error = s
                        .interpreter
                        .error(s.mem, Intrinsic::SyntaxErrorPrototype, why);
                    let given = [s.at(A), error, Value::TRUE, Value::TRUE];
                    return s.run_last(Machine::Settle, given);
                }
                s.catch_at(THREW);
                return s.run(Machine::ReadJson, [text], OWN, READ);
            }
            (s.at(A), text)
        }
        READ => (s.at(A), s.at(OWN)),
        _ => {
            let thrown = s.caught();
            let given = [s.at(A), thrown, Value::TRUE, Value::TRUE];
            return s.run_last(Machine::Settle, given);
        }
    };
    s.run_last(Machine::Settle, [promise, what, Value::FALSE, Value::TRUE])
}

/// The members of the mixin.
pub const BODY: &[Built] = &[
    steps("body", 0, body_of),
    does("bodyUsed", |call| {
        let whose = Whose::of(call.interpreter, call.mem, call.this_node());
        let is_used = whose.body(call.mem) != Value::NULL && whose.is_used(call.mem);
        Ok(Value::boolean(is_used))
    }),
    steps("arrayBuffer", 0, |s| consume(s, BUFFER)),
    steps("bytes", 0, |s| consume(s, BYTES)),
    steps("blob", 0, |s| consume(s, BLOB)),
    steps("formData", 0, |s| consume(s, FORM)),
    steps("text", 1, |s| consume(s, TEXT)),
    steps("json", 1, |s| consume(s, JSON)),
];

fn this(call: &Call<'_, '_>) -> Ref<Response> {
    let this = call.this.as_object();
    let this = this.expect("`this` is checked before an algorithm runs");
    of(platform::state(call.mem, this))
}

/// §5.5 "initialize a response" with what a ResponseInit was converted to and a body with its type.
fn initialized(
    call: &mut Call<'_, '_>,
    init: Value,
    body: Option<(Value, Option<String>)>,
) -> Result<Ref<Response>, Stop> {
    let field = |call: &Call<'_, '_>, i| {
        let fields = *call.mem.get(Row::at(init)).cells;
        fields.get(call.mem, i).expect("a member of a ResponseInit")
    };
    let [given, status, status_text] = [0, 1, 2].map(|i| field(call, i));
    let store = call.interpreter.store;
    let status = status.as_number().expect("a number was made of it") as u32;
    if !(200..=599).contains(&status) {
        let why = format!("The status provided ({status}) is outside the range [200, 599].");
        let why = web(store).message(web(store).context_of(store, call.mem, call.callee), &why);
        return Err(call.range_error(&why));
    }
    // RFC 9112 §4 reason-phrase.
    let is_said = |unit: u16| matches!(unit, 0x09 | 0x20..=0x7E | 0x80..=0xFF);
    if !text::whole(store, call.mem, status_text)
        .units()
        .all(is_said)
    {
        return Err(type_error(call, "Invalid statusText"));
    }
    let list = Headers::new(call.mem, Guard::Response, List::default());
    if given != Value::HOLE
        && let Err(why) = Headers::fill(store, call.mem, list, given)
    {
        return Err(type_error(call, &why));
    }
    let is_null_body = matches!(status, 204 | 205 | 304);
    if is_null_body && body.is_some() {
        return Err(type_error(
            call,
            "Response with null body status cannot have body",
        ));
    }
    let (bytes, kind) = body.unwrap_or((Value::NULL, None));
    if let Some(kind) = kind {
        typed(store, call.mem, list, &kind);
    }
    let (r, new) = call.mem.make::<Response>(0);
    (new.kind, new.status, new.status_text) = (Filter::Default as u16, status, status_text);
    (new.url, new.body) = (Value::name(Name::EMPTY.0), bytes);
    (new.headers, new.headers_object) = (list, Value::HOLE);
    (new.source, new.text) = (Value::HOLE, Value::HOLE);
    new.status_read = Value::int(status as i32);
    Ok(r)
}

/// Gives a list that has no Content-Type that of the body.
pub fn typed(store: &Store, mem: &mut Mem, list: Ref<Headers>, kind: &str) {
    if Headers::get(store, mem, list, "content-type").is_none() {
        let name = Value::name(store.name("Content-Type").0);
        let kind = Value::name(store.name(kind).0);
        let added = Headers::add(store, mem, list, name, kind, false);
        debug_assert!(added.is_ok(), "a type of ours is a header's value");
    }
}

pub const RESPONSE: &[Built] = &[
    does(NEW, |call| {
        let body = match call.given(0) {
            Value::NULL => None,
            v => Some(given(call, v)?),
        };
        let r = initialized(call, call.given(1), body)?;
        let r = object(call.interpreter, call.mem, r);
        platform::made(call, r)
    }),
    does("error", |call| {
        let empty = Value::name(Name::EMPTY.0);
        let headers = Headers::new(call.mem, Guard::Immutable, List::default());
        let (r, new) = call.mem.make::<Response>(0);
        (new.kind, new.url, new.status_text) = (Filter::Error as u16, empty, empty);
        (new.headers, new.headers_object, new.body) = (headers, Value::HOLE, Value::NULL);
        (new.source, new.text) = (Value::HOLE, Value::HOLE);
        Ok(Value::object(object(call.interpreter, call.mem, r)))
    }),
    does("redirect", |call| {
        let address = call.text_of(0).expect("a USVString");
        let (document, given) = (window::document(call.interpreter, call.mem), call.given(0));
        let found = address::resolve_in_utf_8(call.interpreter, call.mem, document, given);
        let Resolved::Is(place) = found else {
            return Err(type_error(
                call,
                &format!("Failed to parse URL from {address}"),
            ));
        };
        let status = call.given(1).as_number().expect("a number was made of it") as u32;
        if !matches!(status, 301 | 302 | 303 | 307 | 308) {
            let store = call.interpreter.store;
            let of = web(store).context_of(store, call.mem, call.callee);
            let why = web(store).message(of, "Invalid status code");
            return Err(call.range_error(&why));
        }
        let store = call.interpreter.store;
        let name = Value::name(store.name("location").0);
        let pair = std::iter::once((name, place));
        let headers = Headers::of_pairs(store, call.mem, pair);
        let empty = Value::name(Name::EMPTY.0);
        let (r, new) = call.mem.make::<Response>(0);
        (new.kind, new.status) = (Filter::Default as u16, status);
        (new.url, new.status_text, new.body) = (empty, empty, Value::NULL);
        (new.headers, new.headers_object) = (headers, Value::HOLE);
        (new.source, new.text) = (Value::HOLE, Value::HOLE);
        new.status_read = Value::int(status as i32);
        Ok(Value::object(object(call.interpreter, call.mem, r)))
    }),
    does("type", |call| {
        let kind = KINDS[usize::from(call.mem.get(this(call)).kind)];
        Ok(Value::name(call.interpreter.store.name(kind).0))
    }),
    does("url", |call| {
        let r = this(call);
        Ok(address(call.interpreter.store, call.mem, r))
    }),
    does("redirected", |call| {
        Ok(Value::boolean(call.mem.get(this(call)).redirected != 0))
    }),
    steps("status", 1, |s| {
        let r = self::of(platform::state(s.mem, s.this_node()));
        Next::Return(need!(status_of(s, r, 1)))
    }),
    steps("ok", 1, |s| {
        let r = self::of(platform::state(s.mem, s.this_node()));
        let status = need!(status_of(s, r, 1));
        let mut is = |compare, with| {
            let question = Question::Compare(compare, status, Value::int(with));
            s.ask_whether(question)
        };
        let is_ok = need!(is(Compare::GreaterEqual, 200)) && need!(is(Compare::Less, 300));
        Next::Return(Value::boolean(is_ok))
    }),
    does("statusText", |call| {
        Ok(call.mem.get(this(call)).status_text)
    }),
    does("headers", |call| {
        let r = this(call);
        let of = call.mem.get(r);
        if of.headers_object != Value::HOLE {
            return Ok(of.headers_object);
        }
        let made = headers::object(call.interpreter, call.mem, of.headers);
        call.mem.edit(r).headers_object = made;
        Ok(made)
    }),
    steps("clone", 0, |s| {
        let r = self::of(platform::state(s.mem, s.this_node()));
        let whose = Whose::Response(r);
        if whose.is_taken(s.mem) {
            return next_type_error(s, "Response body is already used");
        }
        let [body, old] = cloned(s, s.mem.get(r).body);
        whose.set_body(s.mem, old);
        let of = s.mem.get(r);
        let (kind, status, redirected) = (of.kind, of.status, of.redirected);
        let (url, status_text, source, text) = (of.url, of.status_text, of.source, of.text);
        let coming = of.coming;
        let status_read = of.status_read;
        let by = (of.by_request, of.by_entry);
        let headers = Headers::copy(s.mem, of.headers);
        let (r, new) = s.mem.make::<Response>(0);
        (new.kind, new.status, new.redirected) = (kind, status, redirected);
        (new.url, new.status_text, new.body) = (url, status_text, body);
        (new.headers, new.headers_object) = (headers, Value::HOLE);
        (new.source, new.text, new.coming) = (source, text, coming);
        new.status_read = status_read;
        // Who has it by one of these has all of it, whatever a script reads of either.
        (new.by_request, new.by_entry) = by;
        Next::Return(Value::object(object(s.interpreter, s.mem, r)))
    }),
];

/// §5.5 the static `json()`, whose value the page's code may write.
pub const MADE_OF_JSON: &[Built] = &[steps("static json", 1, |s| {
    if s.stage() == 0 {
        let json = s.interpreter.intrinsic(s.mem, Intrinsic::Json);
        let name = Key::Name(s.interpreter.store.name("stringify"));
        let stringify = s.interpreter.get_now(s.mem, json, name);
        return s.call(stringify, Value::UNDEFINED, &[s.given(0)], OWN, 1);
    }
    let written = s.at(OWN);
    if renderer_js::unknown::as_unknown(written).is_some() {
        return crate::convert::text_in(s, OWN, 1);
    }
    if written == Value::UNDEFINED {
        return crate::member::next_type_error(s, "The data is not JSON serializable");
    }
    let given = [s.given(0), s.given(1)];
    let callee = s.object(A);
    let mut call = Call {
        interpreter: s.interpreter,
        mem: s.mem,
        this: Value::UNDEFINED,
        arguments: &given,
        new_target: Value::UNDEFINED,
        callee,
        with: Value::HOLE,
    };
    let body = encoded(call.interpreter.store, call.mem, written);
    match initialized(
        &mut call,
        given[1],
        Some((body, Some("application/json".to_owned()))),
    ) {
        Ok(r) => Next::Return(Value::object(object(call.interpreter, call.mem, r))),
        Err(stop) => crate::member::next(stop),
    }
})];
