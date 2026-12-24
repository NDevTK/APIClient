//! HTML §3.1.4 Resource metadata management, `document.cookie`: what a page writes there it finds at once, and by the same rules as
//! the store of the zone (`cookies`), whose word is the last.
//!
//! What the visit finds comes from outside, so the first read asks for it as one text, and later ones have it. A write changes the
//! path's own rows, which every read puts over that text.
//!
//! Residual: who keeps cookies knows which domains are public suffixes, and what cookies a script cannot see. A write that it
//! refuses for that stands here until the message `Changed` corrects it; until then a page that writes a cookie for `co.uk` finds it.
//! Residual: the attribute is a USVString, by HTML's text, and a DOMString in Chrome 159, which gives no text at all while a cookie
//! has a lone surrogate. Here it has U+FFFD in its place, until the tables of Web IDL say where Chrome's types are others.

use crate::given::Given;
use crate::member::{Act, Built};
use crate::visit::{self, Happened};
use crate::window;
use cookies::{Host, Source, Uri, path_match};
use renderer_base::Text;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, OWN, Step};
use renderer_js::need;
use renderer_js::operate::Fault;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::example;

record! {
    pub struct Cookies = 54 {
        /// 1 once `outside` was asked for.
        is_asked: u16,
        /// How many rows were made: each has its number, which is the order of their creation.
        count: u32,
        /// The text that the path read, or a hole.
        outside: Value,
        /// What the visit finds, and what the path wrote: `Row`s, one behind the other.
        found: List,
        written: List,
    }
}

/// A cookie, or that one was taken away.
#[derive(Clone, Copy)]
struct Row {
    name: Value,
    /// A hole where there is none any more.
    value: Value,
    /// The names of its host or domain and of its path: two cookies of one name that have both alike are one.
    domain: Value,
    path: Value,
    order: u32,
    /// Seconds since 1970.
    expiry: f64,
}

const EACH: u32 = 6;

impl Row {
    fn cells(self) -> [Value; EACH as usize] {
        let number = |v: u32| Value::number(v.into());
        [
            self.name,
            self.value,
            self.domain,
            self.path,
            number(self.order),
            Value::number(self.expiry),
        ]
    }

    fn is_same(&self, other: &Row) -> bool {
        (self.name, self.domain, self.path) == (other.name, other.domain, other.path)
    }

    fn all(mem: &Mem, list: List) -> Vec<Row> {
        let at = |i| list.get(mem, i).expect("a row is whole");
        let number = |i| at(i).as_number().expect("a number of a row");
        let rows = (0..list.len()).step_by(EACH as usize);
        rows.map(|i| Row {
            name: at(i),
            value: at(i + 1),
            domain: at(i + 2),
            path: at(i + 3),
            order: number(i + 4) as u32,
            expiry: number(i + 5),
        })
        .collect()
    }
}

/// The order of a cookie that nothing is known of but its text: such as stand in the text one behind the other.
const FOUND: u32 = 0;

pub const DOCUMENT: &[Built] = &[Built {
    name: "cookie",
    does: Act::Steps(1, read),
    sets: Some(Act::Now(write)),
}];

fn cookies(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<Cookies> {
    let window = window::window(interpreter, mem);
    if let Some(kept) = mem.get(window).cookies.some() {
        return kept;
    }
    let (r, new) = mem.make::<Cookies>(0);
    new.outside = Value::HOLE;
    mem.edit(window).cookies = r;
    r
}

/// Where the document is, as the rules ask: its host, its path and whether its connection is secure. None for one that is
/// "cookie-averse".
struct Address {
    host: String,
    path: String,
    is_secure: bool,
}

impl Address {
    fn of(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Address> {
        let part = |name| window::visited(interpreter, mem, name);
        let host = part("location.hostname");
        let is_secure = match &part("location.protocol")[..] {
            "https:" => true,
            "http:" => is_local(&host),
            // A document of no address is one of who opened it.
            "about:" => false,
            _ => return None,
        };
        let path = part("location.pathname");
        Some(Address {
            host,
            path,
            is_secure,
        })
    }

    fn uri(&self) -> Uri<'_> {
        let host = &self.host[..];
        let is_number = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
        // URL §3.5 Host parsing: a host whose last label is a number is an IPv4 address, and one in brackets an IPv6 address.
        let is_ip = host.starts_with('[') || host.rsplit('.').next().is_some_and(is_number);
        Uri {
            host: if is_ip {
                Host::Ip(host)
            } else {
                Host::Domain(host)
            },
            path: &self.path,
            secure: self.is_secure,
        }
    }
}

/// Secure Contexts §3.1 "Is origin potentially trustworthy?" of a host by plain HTTP, whose cookies may be `Secure` in Chrome.
pub fn is_local(host: &str) -> bool {
    host == "localhost"
        || host.ends_with(".localhost")
        || host == "[::1]"
        || host.starts_with("127.")
}

/// Gives the document what the visit finds: each a set-cookie-string that sets the cookie from its address, the first created
/// first. Before any script runs.
pub fn fill(interpreter: &Interpreter<'_>, mem: &mut Mem, found: &[&str]) {
    for cookie in found {
        let cookie = text::of_str(mem, cookie);
        if let Some(row) = received(interpreter, mem, cookie) {
            let r = cookies(interpreter, mem);
            let list = mem.get(r).found.extend(mem, row.cells());
            mem.edit(r).found = list;
        }
    }
}

/// Has the document find these from now on, and nothing of what it found or wrote before.
pub fn renew(interpreter: &Interpreter<'_>, mem: &mut Mem, found: &[&str]) {
    let r = cookies(interpreter, mem);
    let of = mem.edit(r);
    (of.is_asked, of.outside) = (0, Value::HOLE);
    (of.found, of.written) = (List::default(), List::default());
    fill(interpreter, mem, found);
}

/// What the set-cookie-string sets from this document.
fn received(interpreter: &Interpreter<'_>, mem: &mut Mem, cookie: Value) -> Option<Row> {
    let store = interpreter.store;
    let address = Address::of(interpreter, mem)?;
    let units = text::whole(store, mem, cookie);
    let (bytes, starts) = encoded(&units);
    let source = Source::NonHttp { same_site: true };
    let now = (interpreter.now(mem) / 1000.0).floor();
    let set = cookies::receive(address.uri(), &bytes, source, &|_| false, now as i64).ok()?;
    // Where a part of the bytes stands among the units.
    let mut part = |part: &[u8]| {
        let from = part.as_ptr() as usize - bytes.as_ptr() as usize;
        let at = |byte: usize| starts.partition_point(|start| (*start as usize) < byte) as u32;
        text::cut(
            store,
            mem,
            cookie,
            at(from),
            at(from + part.len()) - at(from),
        )
    };
    let (name, value) = (part(set.name), part(set.value));
    let name = store.intern(text::whole(store, mem, name));
    let domain = String::from_utf8_lossy(&set.domain);
    let path = String::from_utf8_lossy(&set.path);
    let domain = match set.host_only {
        true => store.name(&domain),
        false => store.name(&format!(".{domain}")),
    };
    let r = cookies(interpreter, mem);
    let of = mem.edit(r);
    of.count += 1;
    let is_over = set.expiry < now as i64;
    Some(Row {
        name: Value::name(name.0),
        value: if is_over { Value::HOLE } else { value },
        domain: Value::name(domain.0),
        path: Value::name(store.name(&path).0),
        order: of.count,
        expiry: set.expiry as f64,
    })
}

/// UTF-8 of the units, and at which byte each unit begins.
fn encoded(units: &Text) -> (Vec<u8>, Vec<u32>) {
    let (mut bytes, mut starts) = (Vec::new(), Vec::new());
    for c in char::decode_utf16(units.units()) {
        let c = c.expect("a USVString");
        let start = bytes.len() as u32;
        bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        // The second unit of a pair lies inside of the character.
        starts.extend((start..).take(c.len_utf16()));
    }
    (bytes, starts)
}

fn write(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let is_ours = call.this_node() == window::document(call.interpreter, call.mem);
    let given = example(call.mem, call.given(0)).filter(|v| text::is_text(*v));
    let Some(given) = given else {
        return Err(Stop::Gap("a cookie that is an unknown without an example"));
    };
    if !is_ours {
        return Ok(Value::UNDEFINED);
    }
    let said = text::whole(call.interpreter.store, call.mem, given);
    visit::happened(call.interpreter, || Happened::Cookie(said.to_string()));
    let (interpreter, mem) = (&*call.interpreter, &mut *call.mem);
    let Some(mut row) = received(interpreter, mem, given) else {
        return Ok(Value::UNDEFINED);
    };
    let r = cookies(interpreter, mem);
    let (found, written) = (mem.get(r).found, mem.get(r).written);
    let old = Row::all(mem, written)
        .into_iter()
        .position(|old| old.is_same(&row));
    let before = match old {
        Some(at) => Row::all(mem, written).get(at).copied(),
        None => Row::all(mem, found)
            .into_iter()
            .find(|old| old.is_same(&row)),
    };
    // §5.7 step 23.3 as Chrome has it: the creation-time stays where the value does.
    let units =
        |mem: &Mem, v: Value| (v != Value::HOLE).then(|| text::whole(interpreter.store, mem, v));
    if let Some(before) = before
        && units(mem, before.value) == units(mem, row.value)
    {
        row.order = before.order;
    }
    match old {
        Some(at) => {
            for (i, cell) in row.cells().into_iter().enumerate() {
                written.set(mem, at as u32 * EACH + i as u32, cell);
            }
        }
        None => {
            let written = written.extend(mem, row.cells());
            mem.edit(r).written = written;
        }
    }
    Ok(Value::UNDEFINED)
}

fn read(s: &mut Step<'_, '_>) -> Next {
    let is_ours = s.this_node() == window::document(s.interpreter, s.mem);
    let Some(address) = Address::of(s.interpreter, s.mem).filter(|_| is_ours) else {
        return Next::Return(Value::name(Name::EMPTY.0));
    };
    let r = cookies(s.interpreter, s.mem);
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 && s.mem.get(r).is_asked == 0 {
        let found = Row::all(s.mem, s.mem.get(r).found);
        let now = s.interpreter.now(s.mem) / 1000.0;
        let whole =
            need!(said(store, s.mem, found, &address.path, now).map_err(|fault| s.fault(fault)));
        let source = store.name("document.cookie");
        return s.run(Machine::ReadSource, [Value::name(source.0), whole], OWN, 1);
    }
    if s.stage() == 1 {
        let outside = s.at(OWN);
        let of = s.mem.edit(r);
        (of.is_asked, of.outside) = (1, outside);
    }
    let (outside, written) = (s.mem.get(r).outside, s.mem.get(r).written);
    if written.is_empty() {
        return Next::Return(outside);
    }
    let Some(outside) = example(s.mem, outside).filter(|v| text::is_text(*v)) else {
        return Next::Gap("the cookies of a page that finds an unknown without an example");
    };
    let mut rows = rows_of(store, s.mem, outside, r);
    let written = Row::all(s.mem, written);
    rows.retain(|row| !written.iter().any(|new| new.is_same(row)));
    rows.extend(written);
    let now = s.interpreter.now(s.mem) / 1000.0;
    let whole = need!(said(store, s.mem, rows, &address.path, now).map_err(|fault| s.fault(fault)));
    s.work.charge(text::len(store, s.mem, whole).into());
    Next::Return(whole)
}

/// The cookies of a text that the path found. One that the visit found too has its place, and any other is taken for one of the
/// whole host.
fn rows_of(store: &Store, mem: &mut Mem, whole: Value, r: Ref<Cookies>) -> Vec<Row> {
    let units: Vec<u16> = text::units(store, mem, whole);
    let mut known = Row::all(mem, mem.get(r).found);
    let mut rows = Vec::new();
    let mut from = 0;
    for part in units.split(|unit| *unit == u16::from(b';')) {
        let blank = part.iter().take_while(|unit| **unit == 0x20).count();
        let (start, end) = (from + blank, from + part.len());
        from = end + 1;
        if start == end {
            continue;
        }
        let equals = units[start..end]
            .iter()
            .position(|unit| *unit == u16::from(b'='));
        let name = Text::from_units(&units[start..start + equals.unwrap_or(0)]);
        let name = Value::name(store.intern(name).0);
        let start = start + equals.map_or(0, |at| at + 1);
        let value = text::cut(store, mem, whole, start as u32, (end - start) as u32);
        let at = known.iter().position(|row| row.name == name);
        let row = at.map(|at| known.remove(at)).unwrap_or(Row {
            name,
            value,
            domain: Value::HOLE,
            path: Value::name(store.name("/").0),
            order: FOUND,
            expiry: f64::INFINITY,
        });
        rows.push(Row { value, ..row });
    }
    rows
}

/// §5.8.3 Retrieval Algorithm: the cookies that stand for a document of this path, as one text.
fn said(
    store: &Store,
    mem: &mut Mem,
    mut rows: Vec<Row>,
    path: &str,
    now: f64,
) -> Result<Value, Fault> {
    let path_of = |row: &Row| {
        let path = row.path.as_name().expect("a path is a name");
        store.text(Name(path)).to_string()
    };
    rows.retain(|row| {
        let stands = row.value != Value::HOLE && row.expiry >= now.floor();
        stands && path_match(path.as_bytes(), path_of(row).as_bytes())
    });
    rows.sort_by_key(|row| (std::cmp::Reverse(path_of(row).len()), row.order));
    let named = |text: &str| Value::name(store.name(text).0);
    let mut whole = named("");
    for (i, row) in rows.iter().enumerate() {
        let is_named = row.name != named("");
        let parts = [
            named(if i > 0 { "; " } else { "" }),
            row.name,
            named(if is_named { "=" } else { "" }),
            row.value,
        ];
        for part in parts {
            whole = text::join(store, mem, whole, part)?;
        }
    }
    Ok(whole)
}
