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

use crate::browser;
use crate::cookie_store;
use crate::exception;
use crate::given::Given;
use crate::member::{Act, Built};
use crate::root;
use crate::visit::{self, Happened};
use crate::window;
use cookies::{Host, SameSite, Source, Uri, path_match};
use renderer_base::Text;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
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
pub struct Row {
    pub name: Value,
    /// A hole where there is none any more.
    pub value: Value,
    /// The names of its host or domain and of its path: two cookies of one name that have both alike are one, but for one
    /// that is `Partitioned` and one that is not. A domain begins with a dot.
    domain: Value,
    path: Value,
    order: u32,
    /// Seconds since 1970, or infinity.
    expiry: f64,
    /// Which of `attribute` it has.
    attributes: u32,
    /// The how manieth the scripts of the page set it was, or 0 for one that the visit found.
    number: u32,
}

const EACH: u32 = 8;

/// What a cookie is beside its name, its value and where it goes.
mod attribute {
    pub const SECURE: u32 = 1;
    pub const PARTITIONED: u32 = 2;
    pub const STRICT: u32 = 4;
    /// `SameSite=None`.
    pub const EVERYWHERE: u32 = 8;
}

impl Row {
    /// Cookie Store API "create a CookieListItem", with the members that Chrome 159 gives it, or those of one that is gone.
    pub fn item(&self, interpreter: &mut Interpreter<'_>, mem: &mut Mem, is_there: bool) -> Value {
        let store = interpreter.store;
        let domain = self
            .domain
            .as_name()
            .map(|name| store.text(Name(name)).to_string());
        let domain = match domain
            .as_deref()
            .and_then(|domain| domain.strip_prefix('.'))
        {
            Some(domain) => Value::name(store.name(domain).0),
            None => Value::NULL,
        };
        let has = |attribute| self.attributes & attribute != 0;
        let same_site = match () {
            () if has(attribute::STRICT) => "strict",
            () if has(attribute::EVERYWHERE) => "none",
            () => "lax",
        };
        let expires = match self.expiry.is_finite() {
            true => Value::number(self.expiry * 1000.0),
            false => Value::NULL,
        };
        let all = [
            ("domain", domain, true),
            ("expires", expires, is_there),
            ("name", self.name, true),
            (
                "partitioned",
                Value::boolean(has(attribute::PARTITIONED)),
                true,
            ),
            ("path", self.path, true),
            ("sameSite", Value::name(store.name(same_site).0), is_there),
            ("secure", Value::boolean(has(attribute::SECURE)), true),
            ("value", self.value, is_there),
        ];
        let all = all.into_iter().filter(|of| of.2);
        browser::object(interpreter, mem, all.map(|of| (of.0, of.1)))
    }

    fn cells(self) -> [Value; EACH as usize] {
        let number = |v: u32| Value::number(v.into());
        [
            self.name,
            self.value,
            self.domain,
            self.path,
            number(self.order),
            Value::number(self.expiry),
            number(self.attributes),
            number(self.number),
        ]
    }

    fn path_text(&self, store: &Store) -> String {
        let path = self.path.as_name().expect("a path is a name");
        store.text(Name(path)).to_string()
    }

    fn is_same(&self, other: &Row) -> bool {
        let is_partitioned = |row: &Row| row.attributes & attribute::PARTITIONED != 0;
        (self.name, self.domain, self.path) == (other.name, other.domain, other.path)
            && is_partitioned(self) == is_partitioned(other)
    }

    fn stands(&self, now: f64) -> bool {
        self.value != Value::HOLE && self.expiry >= now.floor()
    }

    fn all(mem: &Mem, list: Cells) -> Vec<Row> {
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
            attributes: number(i + 6) as u32,
            number: number(i + 7) as u32,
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
    let of = root::partition(interpreter, mem);
    if let Some(kept) = mem.get(of).cookies.some() {
        return kept;
    }
    let (r, new) = mem.make::<Cookies>(0);
    new.outside = Value::HOLE;
    mem.edit(of).cookies = r;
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
        let part = |name| window::principal_part(interpreter, mem, name);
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
/// first. It takes the place of what the documents that share it had of the same cookie. Before any script of it runs.
pub fn fill(interpreter: &Interpreter<'_>, mem: &mut Mem, found: &[&str]) {
    let r = cookies(interpreter, mem);
    for cookie in found {
        let cookie = text::of_str(mem, cookie);
        if let Some(row) = received(interpreter, mem, cookie, true) {
            let of = mem.edit(r);
            let [found, written] = [&mut of.found, &mut of.written].map(std::mem::take);
            let [found, written] = [found, written].map(|list| without(mem, list, &row));
            let found = found.extend(mem, row.cells());
            let of = mem.edit(r);
            (of.found, of.written) = (found, written);
        }
    }
    let of = mem.edit(r);
    (of.is_asked, of.outside) = (0, Value::HOLE);
}

/// The rows of the list but for those of this cookie.
fn without(mem: &mut Mem, list: List, row: &Row) -> List {
    let mut all = Row::all(mem, *list);
    let count = all.len();
    all.retain(|old| !old.is_same(row));
    match all.len() == count {
        true => list,
        false => List::default().extend(mem, all.into_iter().flat_map(Row::cells)),
    }
}

/// Gives the document whose scripts did not run yet these in the place of what the visit found. What `document.cookie` reads then.
pub fn anew(interpreter: &Interpreter<'_>, mem: &mut Mem, found: &[&str]) -> String {
    let r = cookies(interpreter, mem);
    let of = mem.edit(r);
    (of.found, of.written) = (List::default(), List::default());
    fill(interpreter, mem, found);
    let Some(address) = Address::of(interpreter, mem) else {
        return String::new();
    };
    let found = Row::all(mem, *mem.get(r).found);
    let now = interpreter.now(mem) / 1000.0;
    let store = interpreter.store;
    let whole = said(store, mem, found, &address.path, now);
    let whole = whole.map(|whole| text::whole(store, mem, whole).to_string());
    whole.unwrap_or_default()
}

/// Has the document whose realm runs find these from now on, in which are so many of what the scripts of the page set. What they set since then
/// stands as they did, and so does what this document does not see, for others that share it.
pub fn renew(interpreter: &mut Interpreter<'_>, mem: &mut Mem, found: &[String], written: u32) {
    let store = interpreter.store;
    let Some(address) = Address::of(interpreter, mem) else {
        return;
    };
    let r = cookies(interpreter, mem);
    let now = interpreter.now(mem) / 1000.0;
    let sees = |row: &Row| path_match(address.path.as_bytes(), row.path_text(store).as_bytes());
    let old = [*mem.get(r).found, *mem.get(r).written].map(|list| Row::all(mem, list));
    let is_later = |row: &Row| row.number > written;
    let later: Vec<Row> = old[1].iter().copied().filter(is_later).collect();
    let is_over = |row: &Row| later.iter().any(|new| new.is_same(row));
    let [mut stays, mut wrote] = old.clone();
    stays.retain(|row| !sees(row));
    wrote.retain(|row| !sees(row) || is_later(row));
    let mut came = Vec::new();
    for cookie in found {
        let cookie = text::of_str(mem, cookie);
        came.extend(received(interpreter, mem, cookie, true));
    }
    let same = |row: &Row| came.iter().find(|new| new.is_same(row));
    wrote.retain(|row| is_later(row) || same(row).is_none());
    // Behind those that were there before them.
    for row in wrote.iter_mut().filter(|row| is_later(row)) {
        let of = mem.edit(r);
        of.count += 1;
        row.order = same(row).map_or(of.count, |of| of.order);
    }
    stays.extend(came.iter().copied());
    for (list, rows) in [(0, stays), (1, wrote)] {
        let list_of = List::default().extend(mem, rows.into_iter().flat_map(Row::cells));
        let of = mem.edit(r);
        *[&mut of.found, &mut of.written][list] = list_of;
    }
    let of = mem.edit(r);
    (of.is_asked, of.outside) = (0, Value::HOLE);

    // What was seen before, and what is seen now, but for what a script here set since.
    let [found, wrote] = old;
    let is_hidden = |row: &Row| wrote.iter().any(|new| new.is_same(row));
    let mut before: Vec<Row> = found.into_iter().filter(|row| !is_hidden(row)).collect();
    before.extend(&wrote);
    let is_seen = |row: &Row| sees(row) && row.stands(now) && !is_over(row);
    before.retain(is_seen);
    came.retain(is_seen);
    let units = |mem: &Mem, row: &Row| text::whole(store, mem, row.value);
    let is_as = |mem: &Mem, a: &Row, b: &Row| {
        a.is_same(b) && a.attributes == b.attributes && units(mem, a) == units(mem, b)
    };
    let gone = before
        .iter()
        .filter(|old| !came.iter().any(|new| new.is_same(old)));
    let new = came
        .iter()
        .filter(|new| !before.iter().any(|old| is_as(mem, old, new)));
    let all: Vec<(Row, bool)> = (gone.map(|row| (*row, false)))
        .chain(new.map(|row| (*row, true)))
        .collect();
    for (row, is_there) in all {
        cookie_store::changed(interpreter, mem, &row, is_there);
    }
}

/// What the set-cookie-string sets from this document.
fn received(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    cookie: Value,
    same_site: bool,
) -> Option<Row> {
    let store = interpreter.store;
    let address = Address::of(interpreter, mem)?;
    let units = text::whole(store, mem, cookie);
    let (bytes, starts) = encoded(&units);
    let source = Source::NonHttp { same_site };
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
        expiry: match set.expiry {
            i64::MAX => f64::INFINITY,
            expiry => expiry as f64,
        },
        attributes: [
            (set.secure_only, attribute::SECURE),
            (set.partitioned, attribute::PARTITIONED),
            (set.same_site == SameSite::Strict, attribute::STRICT),
            (set.same_site == SameSite::None, attribute::EVERYWHERE),
        ]
        .iter()
        .map(|(is_set, attribute)| if *is_set { *attribute } else { 0 })
        .sum(),
        number: 0,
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
    if let Some(why) = root::refuses(call.interpreter, call.mem, "Cookies are") {
        return Err(exception::throw(call, "SecurityError", &why));
    }
    sets(call.interpreter, call.mem, given);
    Ok(Value::UNDEFINED)
}

/// Whether the document sets a cookie by this set-cookie-string.
pub fn sets(interpreter: &mut Interpreter<'_>, mem: &mut Mem, given: Value) -> bool {
    if Address::of(interpreter, mem).is_none() {
        return false;
    }
    let said = text::whole(interpreter.store, mem, given);
    visit::happened(interpreter, mem, || Happened::Cookie(said.to_string()));
    let site = window::site(interpreter, mem);
    mem.edit(site).baked += 1;
    let same_site = !root::is_cross_site(interpreter, mem);
    let Some(mut row) = received(interpreter, mem, given, same_site) else {
        return false;
    };
    row.number = mem.get(site).baked;
    let r = cookies(interpreter, mem);
    let (found, written) = (*mem.get(r).found, *mem.get(r).written);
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
            let written = std::mem::take(&mut mem.edit(r).written).extend(mem, row.cells());
            mem.edit(r).written = written;
        }
    }
    let now = interpreter.now(mem) / 1000.0;
    let before = before.filter(|before| before.stands(now));
    let is_new = before.is_none_or(|before| {
        units(mem, before.value) != units(mem, row.value)
            || (before.expiry, before.attributes) != (row.expiry, row.attributes)
    });
    match (row.value, before) {
        (Value::HOLE, None) => {}
        (Value::HOLE, Some(before)) => cookie_store::changed(interpreter, mem, &before, false),
        _ if is_new => cookie_store::changed(interpreter, mem, &row, true),
        _ => {}
    }
    true
}

/// The cookies of the text that `read` gave the document.
pub fn listed(
    store: &Store,
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    whole: Value,
) -> Vec<Row> {
    let r = cookies(interpreter, mem);
    let (found, written) = (*mem.get(r).found, *mem.get(r).written);
    let mut known = Row::all(mem, written);
    known.retain(|row| row.value != Value::HOLE);
    known.extend(Row::all(mem, found));
    rows_of(store, mem, whole, known)
}

pub fn read(s: &mut Step<'_, '_>) -> Next {
    let is_ours = s.this_node() == window::document(s.interpreter, s.mem);
    let refused = root::refuses(s.interpreter, s.mem, "Cookies are");
    if let Some(why) = refused.filter(|_| is_ours) {
        return exception::next(s, "SecurityError", &why);
    }
    let Some(address) = Address::of(s.interpreter, s.mem).filter(|_| is_ours) else {
        return Next::Return(Value::name(Name::EMPTY.0));
    };
    let r = cookies(s.interpreter, s.mem);
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 && s.mem.get(r).is_asked == 0 {
        let found = Row::all(s.mem, *s.mem.get(r).found);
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
    let (outside, written) = (s.mem.get(r).outside, *s.mem.get(r).written);
    if written.is_empty() {
        return Next::Return(outside);
    }
    let Some(outside) = example(s.mem, outside).filter(|v| text::is_text(*v)) else {
        return Next::Gap("the cookies of a page that finds an unknown without an example");
    };
    let known = Row::all(s.mem, *s.mem.get(r).found);
    let mut rows = rows_of(store, s.mem, outside, known);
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
fn rows_of(store: &Store, mem: &mut Mem, whole: Value, mut known: Vec<Row>) -> Vec<Row> {
    let units: Vec<u16> = text::units(store, mem, whole);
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
            attributes: 0,
            number: 0,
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
    let path_of = |row: &Row| row.path_text(store);
    rows.retain(|row| row.stands(now) && path_match(path.as_bytes(), path_of(row).as_bytes()));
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
