//! HTML §4.6.3 API for a and area elements: HTMLHyperlinkElementUtils, whose attributes are parts of the address in `href`.
//!
//! Each reads or writes its part as the attribute of URL's of the same name does (`url`), of an object that no script sees.

use crate::given::Given;
use crate::member::{Act, Built, web};
use crate::url::{self, holder};
use crate::{address, element, node, platform, url_record};
use ::url::{Front, Url};
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{Ref, Value};
use renderer_idl::Home;
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue};
use renderer_js::store::Name;

type Run = fn(&mut Step<'_, '_>) -> Next;

const fn part(name: &'static str, get: Run, set: Run) -> Built {
    Built {
        name,
        does: Act::Steps(CELLS, get),
        sets: Some(Act::Steps(CELLS, set)),
    }
}

/// The first two are the machine's that reads or writes the part, which has all stages up to `READY`.
const CELLS: u8 = 3;
const ELEMENT: usize = OWN + 2;
const READY: i32 = 100;
const WRITTEN: i32 = 101;

pub const LINK: &[Built] = &[
    Built {
        name: "href",
        does: Act::Steps(CELLS, |s| read(s, url::href, given)),
        sets: Some(Act::Steps(0, |s| {
            let (this, v) = (s.this_node(), s.given(0));
            put(s, this, v)
        })),
    },
    Built {
        name: "origin",
        does: Act::Steps(CELLS, |s| read(s, origin, none)),
        sets: None,
    },
    part(
        "protocol",
        |s| {
            let colon =
                |s: &mut Step<'_, '_>| Next::Return(Value::name(s.interpreter.store.name(":").0));
            read(s, |s| front(s, |front| front.protocol().into()), colon)
        },
        |s| write(s, |s| url::write_front(s, Url::set_protocol)),
    ),
    part(
        "username",
        |s| read(s, |s| front(s, |front| front.username().into()), none),
        |s| write(s, |s| url::write_front(s, Url::set_username)),
    ),
    part(
        "password",
        |s| read(s, |s| front(s, |front| front.password().into()), none),
        |s| write(s, |s| url::write_front(s, Url::set_password)),
    ),
    part(
        "host",
        |s| read(s, |s| front(s, |front| front.host().into()), none),
        |s| write(s, |s| url::write_front(s, Url::set_host)),
    ),
    part(
        "hostname",
        |s| read(s, |s| front(s, |front| front.host_name().into()), none),
        |s| write(s, |s| url::write_front(s, Url::set_hostname)),
    ),
    part(
        "port",
        |s| {
            read(
                s,
                |s| {
                    front(s, |front| {
                        front.port().map_or(String::new(), |port| port.to_string())
                    })
                },
                none,
            )
        },
        |s| write(s, |s| url::write_front(s, Url::set_port)),
    ),
    part(
        "pathname",
        |s| read(s, url::pathname, none),
        |s| write(s, url::set_pathname),
    ),
    part(
        "search",
        |s| read(s, url::search, none),
        |s| write(s, url::set_search),
    ),
    part(
        "hash",
        |s| read(s, url::hash, none),
        |s| write(s, url::set_hash),
    ),
];

/// The member of an `a` element alone: its text content.
pub const TEXT: &[Built] = &[Built {
    name: "text",
    does: Act::Steps(2, node::text_content),
    sets: Some(Act::Steps(0, node::set_text_content)),
}];

fn front(s: &mut Step<'_, '_>, read: fn(Front<'_>) -> String) -> Next {
    let text = url_record::front(s.interpreter.store, s.mem, url::address_of(s), read);
    Next::Return(renderer_js::text::of_str(s.mem, &text))
}

fn origin(s: &mut Step<'_, '_>) -> Next {
    let url = url_record::url(s.interpreter.store, s.mem, url::address_of(s));
    Next::Return(renderer_js::text::of_str(s.mem, &url.origin().to_string()))
}

fn none(_: &mut Step<'_, '_>) -> Next {
    Next::Return(Value::name(Name::EMPTY.0))
}

/// The attribute as it was given.
fn given(s: &mut Step<'_, '_>) -> Next {
    let name = QName::plain(s.interpreter.store.name("href"));
    let href = attributes::get(s.mem, s.this_node(), name);
    Next::Return(href.unwrap_or(Value::name(Name::EMPTY.0)))
}

fn put(s: &mut Step<'_, '_>, this: Ref<Object>, v: Value) -> Next {
    let name = QName::plain(s.interpreter.store.name("href"));
    element::change_of(s.interpreter, s.mem, this, name, Some(v));
    Next::Return(Value::UNDEFINED)
}

/// "Reinitialize url", and then `run` for the object of the address, or `otherwise` where there is none.
fn read(s: &mut Step<'_, '_>, run: Run, otherwise: Run) -> Next {
    let this = s.object(B);
    if platform::interface_of(s.interpreter.store, s.mem, this) == Some(Home::URL) {
        return run(s);
    }
    if s.stage() == 0 {
        let name = QName::plain(s.interpreter.store.name("href"));
        let Some(href) = attributes::get(s.mem, this, name) else {
            return otherwise(s);
        };
        let base = address::base_of(s.interpreter, s.mem, s.mem.get(this).owner());
        return s.run(
            web(s.interpreter.store).parse_address,
            [href, base],
            OWN,
            READY,
        );
    }
    let Some(address) = url_record::at(s.at(OWN)) else {
        return otherwise(s);
    };
    let holder = holder(s.interpreter, s.mem, address);
    s.set(ELEMENT, Value::object(this));
    s.set(B, Value::object(holder));
    s.to(0)
}

/// The same for a setter, and then "update href".
fn write(s: &mut Step<'_, '_>, run: Run) -> Next {
    if s.stage() != WRITTEN {
        let next = read(s, run, |_| Next::Return(Value::UNDEFINED));
        let is_written = matches!(next, Next::Return(_)) && s.at(ELEMENT) != Value::HOLE;
        return if is_written { s.to(WRITTEN) } else { next };
    }
    let address = url::address_of(s);
    let href = need!(url_record::href(s, address));
    let element = s.object(ELEMENT);
    put(s, element, href)
}
