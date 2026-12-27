//! Cookie Store API §3 The CookieStore interface and §5 The CookieChangeEvent interface, over the cookies of `cookie`.
//!
//! Residual. Not covered: a change of nothing but when a cookie ends, by a reply or by another document, and the documents of one origin beside
//! the one that hears of it. The next diff builds: the ends compared, once the store of the zone says them to the second as the scripts' own
//! are, and `cookie::renew` for each window. Absence shows as: no event `change` for a cookie that lasts longer now, or in a frame.

use crate::cookie::{self, Row as Cookie};
use crate::given::Given;
use crate::member::{Built, does, next_type_error, steps, web};
use crate::{event, platform, tasks, window};
use renderer_heap::{List, Mem, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::realm::Intrinsic;
use renderer_js::text;
use url::Url;

pub const WINDOW: &[Built] = &[does("cookieStore", |call| {
    platform::same(call, "cookieStore", Home::CookieStore)
})];

pub const STORE: &[Built] = &[
    steps("get", 2, |s| reads(s, true)),
    steps("getAll", 2, |s| reads(s, false)),
    steps("set", 1, |s| {
        let store = s.interpreter.store;
        let mut new = if text::is_text(s.given(0)) {
            Writes {
                name: s.given(0),
                value: s.given(1),
                domain: Value::NULL,
                path: Value::name(store.name("/").0),
                ends: Value::NULL,
                lasts: Value::NULL,
                same_site: Value::name(store.name("strict").0),
                is_partitioned: false,
            }
        } else {
            // The members of CookieInit in the order of their names.
            let [
                domain,
                ends,
                lasts,
                name,
                partitioned,
                path,
                same_site,
                value,
            ] = [0, 1, 2, 3, 4, 5, 6, 7].map(|i| s.given_field(0, i));
            Writes {
                name,
                value,
                domain,
                path,
                ends,
                lasts,
                same_site,
                is_partitioned: partitioned == Value::TRUE,
            }
        };
        writes(s, &mut new)
    }),
    steps("delete", 1, |s| {
        let store = s.interpreter.store;
        let [domain, name, partitioned, path] = match text::is_text(s.given(0)) {
            true => [
                Value::NULL,
                s.given(0),
                Value::FALSE,
                Value::name(store.name("/").0),
            ],
            // Those of CookieStoreDeleteOptions.
            false => [0, 1, 2, 3].map(|i| s.given_field(0, i)),
        };
        // A cookie without a name is there by its value only, so the one that takes its place has one.
        let is_named = text::len(store, s.mem, name) > 0;
        let value = if is_named { "" } else { "deleted" };
        let mut new = Writes {
            name,
            value: Value::name(store.name(value).0),
            domain,
            path,
            ends: Value::NULL,
            lasts: Value::int(0),
            same_site: Value::name(store.name("strict").0),
            is_partitioned: partitioned == Value::TRUE,
        };
        writes(s, &mut new)
    }),
];

/// What "set a cookie" is given.
struct Writes {
    name: Value,
    value: Value,
    domain: Value,
    path: Value,
    /// `expires` and `maxAge`, or null.
    ends: Value,
    lasts: Value,
    same_site: Value,
    is_partitioned: bool,
}

/// A text without the blanks and tabs at its ends.
fn trimmed(s: &mut Step<'_, '_>, v: Value) -> Value {
    let store = s.interpreter.store;
    let units = text::units(store, s.mem, v);
    let is_blank = |unit: &&u16| matches!(**unit, 0x20 | 0x09);
    let start = units.iter().take_while(is_blank).count();
    let end = units[start..].iter().rev().take_while(is_blank).count();
    let len = units.len() - start - end;
    text::cut(store, s.mem, v, start as u32, len as u32)
}

/// §7.4 "set a cookie", with the refusals of Chrome 159: the set-cookie-string is what `document.cookie` would be given.
fn writes(s: &mut Step<'_, '_>, new: &mut Writes) -> Next {
    let store = s.interpreter.store;
    (new.name, new.value) = (trimmed(s, new.name), trimmed(s, new.value));
    let said = |s: &Step<'_, '_>, v| text::whole(store, s.mem, v).to_string();
    let (name, value) = (said(s, new.name), said(s, new.value));
    let domain = (new.domain != Value::NULL).then(|| said(s, new.domain));
    let path = said(s, new.path);
    let host = window::visited(s.interpreter, s.mem, "location.hostname");
    let is_of_host = name.starts_with("__Host-");
    let is_apart = |domain: &str| {
        let domain = domain.to_ascii_lowercase();
        let above = host.strip_suffix(&domain[..]);
        !above.is_some_and(|above| above.is_empty() || above.ends_with('.'))
    };
    let why = if name.contains('=') {
        "Cookie name cannot contain '='"
    } else if name.is_empty() && value.contains('=') {
        "Cookie value cannot contain '=' if the name is empty"
    } else if name.is_empty() && value.is_empty() {
        "Cookie name and value both cannot be empty"
    } else if new.ends != Value::NULL && new.lasts != Value::NULL {
        "Cookie expires and maxAge cannot both be specified"
    } else if is_of_host && domain.is_some() {
        "Cookies with \"__Host-\" prefix cannot have a domain"
    } else if domain
        .as_ref()
        .is_some_and(|domain| domain.starts_with('.'))
    {
        "Cookie domain cannot start with \".\""
    } else if domain.as_deref().is_some_and(is_apart) {
        "Cookie domain must domain-match current host"
    } else if is_of_host && path != "/" {
        "Cookies with \"__Host-\" prefix cannot have a non-\"/\" path"
    } else if !path.is_empty() && !path.starts_with('/') {
        "Cookie path must start with \"/\""
    } else {
        ""
    };
    if !why.is_empty() {
        return next_type_error(s, why);
    }
    let mut attributes = String::from("; Secure");
    match &said(s, new.same_site)[..] {
        "strict" => attributes += "; SameSite=Strict",
        "none" => attributes += "; SameSite=None",
        _ => attributes += "; SameSite=Lax",
    }
    if let Some(domain) = &domain {
        attributes += &format!("; Domain={domain}");
    }
    if !path.is_empty() {
        attributes += &format!("; Path={path}");
    }
    if new.is_partitioned {
        attributes += "; Partitioned";
    }
    let lasts = match (new.lasts.as_number(), new.ends.as_number()) {
        (Some(lasts), _) => Some(lasts),
        (_, Some(ends)) => Some((ends - s.interpreter.now(s.mem)) / 1000.0),
        _ => None,
    };
    if let Some(lasts) = lasts {
        attributes += &format!("; Max-Age={}", lasts.floor() as i64);
    }
    let is_malformed = |c: char| c.is_control() && c != '\t' || c == ';';
    let is_malformed = [&name, &value, &attributes[9..].replace("; ", "")]
        .iter()
        .any(|part| part.contains(is_malformed));
    let equals = Value::name(store.name("=").0);
    let attributes = text::of_str(s.mem, &attributes);
    let mut whole = new.name;
    for part in [equals, new.value, attributes] {
        match text::join(store, s.mem, whole, part) {
            Ok(joined) => whole = joined,
            Err(fault) => return s.fault(fault),
        }
    }
    if is_malformed || !cookie::sets(s.interpreter, s.mem, whole) {
        let why = "Cookie was malformed and could not be stored, due to problem(s) while parsing.";
        return next_type_error(s, why);
    }
    settled(s, Value::UNDEFINED)
}

/// A promise that a task keeps with the value, as the answer of who keeps the cookies comes.
fn settled(s: &mut Step<'_, '_>, value: Value) -> Next {
    let promise = s.interpreter.new_promise(s.mem);
    let given = [promise, value, Value::FALSE];
    tasks::queue(s.interpreter, s.mem, Machine::Settle, given);
    Next::Return(promise)
}

/// §7.1 "query cookies", of which get() has the first.
fn reads(s: &mut Step<'_, '_>, is_one: bool) -> Next {
    const READ: usize = OWN;
    let store = s.interpreter.store;
    let given = s.given(0);
    // The members of CookieStoreGetOptions.
    let [name, address] = match given {
        Value::HOLE => [Value::HOLE; 2],
        given if text::is_text(given) => [given, Value::HOLE],
        _ => [0, 1].map(|i| s.given_field(0, i)),
    };
    if s.stage() == 0 {
        if is_one && name == Value::HOLE && address == Value::HOLE {
            return next_type_error(s, "CookieStoreGetOptions must not be empty");
        }
        if address != Value::HOLE {
            let own = window::visited(s.interpreter, s.mem, "location.href");
            let given = text::whole(store, s.mem, address).to_string();
            let own = Url::parse(&own, None);
            let given = Url::parse(&given, own.as_ref());
            let bare = |url: Option<Url>| {
                let whole = url?.to_string();
                Some(whole.split('#').next().unwrap_or("").to_owned())
            };
            if bare(given) != bare(own) {
                return next_type_error(s, "URL must match the document URL");
            }
        }
        let document = Value::object(window::document(s.interpreter, s.mem));
        let given = [Value::UNDEFINED, document];
        return s.run(web(store).cookies_read, given, READ, 1);
    }
    if s.stage() == 1 {
        return crate::convert::text_in(s, READ, 2);
    }
    let whole = s.at(READ);
    let mut all = cookie::listed(store, s.interpreter, s.mem, whole);
    if name != Value::HOLE {
        let name = trimmed(s, name);
        let name = store.intern(text::whole(store, s.mem, name));
        all.retain(|row| row.name == Value::name(name.0));
    }
    if is_one {
        let found = match all.first() {
            Some(row) => row.item(s.interpreter, s.mem, true),
            None => Value::NULL,
        };
        return settled(s, found);
    }
    let mut list = List::default();
    for row in all {
        let item = row.item(s.interpreter, s.mem, true);
        list = list.push(s.mem, item);
    }
    let list = s.array(list);
    settled(s, list)
}

/// §8 "process cookie changes": the store that a script asked for hears that the cookie is there now, or is gone.
pub fn changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem, row: &Cookie, is_there: bool) {
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    let name = platform::own_name(interpreter.store, "cookieStore");
    let Some(kept) = interpreter.own_name(mem, global, name) else {
        return;
    };
    let item = row.item(interpreter, mem, is_there);
    let mut lists = [List::default(), List::default()];
    let which = usize::from(!is_there);
    lists[which] = std::mem::take(&mut lists[which]).push(mem, item);
    let [there, gone] = lists.map(|list| Row::value(Row::of(mem, list)));
    let (home, given) = (
        Home::CookieChangeEvent,
        [("changed", there), ("deleted", gone)],
    );
    let event = event::create(interpreter, mem, home, "change", 0, &given);
    let given = [Value::object(event), kept.value, Value::int(0)];
    tasks::queue(interpreter, mem, web(interpreter.store).dispatch, given);
}
