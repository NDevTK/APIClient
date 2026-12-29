//! What a page does to its caches, in the words of the zone, and what that says came of it in those of the page.

use crate::requests::{bytes, units};
use apiclient_messages::caches as zone;
use apiclient_messages::{Bytes, List, Request, Str};
use renderer_solver::caches::{Cache, Change, Does, Done, Entry, Head, New, Of};
use renderer_solver::{Filter, Reply};

/// `number`: that of the zone for a request, by the one that the page calls it. None for what no message holds.
pub fn does(does: &Does, number: impl Fn(u32) -> Option<Request>) -> Option<zone::Does> {
    let new = |of: &New| {
        let kept = match &of.of {
            Of::Reply(request) => zone::Of::Reply {
                request: number(*request)?,
            },
            Of::Entry(entry) => zone::Of::Entry { entry: *entry },
            Of::Made(of) => zone::Of::Made { head: head(of)? },
        };
        let body = match &of.body {
            Some(body) => Some(Bytes::new(&body[..])?),
            None => None,
        };
        Some(zone::New {
            address: Str::new(&of.address[..])?,
            headers: headers(&of.headers)?,
            of: kept,
            body,
        })
    };
    Some(match does {
        Does::Finds => zone::Does::Finds,
        Does::Opens(name) => zone::Does::Opens {
            name: Str::new(&name[..])?,
        },
        Does::Deletes(cache) => zone::Does::Deletes { cache: *cache },
        Does::Puts(cache, all) => zone::Does::Puts {
            cache: *cache,
            entries: List::new(all.iter().map(new).collect::<Option<Vec<_>>>()?)?,
        },
        Does::TakesOut(cache, all) => zone::Does::TakesOut {
            cache: *cache,
            entries: List::new(all.clone())?,
        },
        Does::Reads(entry) => zone::Does::Reads { entry: *entry },
    })
}

fn headers(all: &[(String, String)]) -> Option<List<zone::Header, 4096>> {
    let one = |(name, value): &(String, String)| {
        Some(zone::Header {
            name: Str::new(&name[..])?,
            value: Bytes::new(bytes(value))?,
        })
    };
    List::new(all.iter().map(one).collect::<Option<Vec<_>>>()?)
}

pub fn head(of: &Head) -> Option<zone::Head> {
    Some(zone::Head {
        kind: match of.kind {
            Filter::Basic => zone::Kind::Basic,
            Filter::Cors => zone::Kind::Cors,
            Filter::Default => zone::Kind::Default,
            Filter::Error => zone::Kind::Error,
            Filter::Opaque => zone::Kind::Opaque,
            Filter::OpaqueRedirect => zone::Kind::OpaqueRedirect,
        },
        address: Str::new(&of.address[..])?,
        redirected: of.redirected,
        status: of.status.into(),
        status_text: Bytes::new(bytes(&of.status_text))?,
        headers: headers(&of.headers)?,
    })
}

pub fn done(of: zone::Done) -> Done {
    match of {
        zone::Done::Changed { change: of } => Done::Changed(change(&of)),
        zone::Done::Apart => Done::Apart,
        zone::Done::TooMuch => Done::TooMuch,
        zone::Done::IsPart => Done::IsPart,
        zone::Done::Found { caches } => Done::Found(caches.iter().map(cache).collect()),
    }
}

fn cache(of: &zone::Cache) -> Cache {
    Cache {
        number: of.number,
        name: of.name.to_string(),
        entries: of.entries.iter().map(entry).collect(),
    }
}

fn entry(of: &zone::Entry) -> Entry {
    let headers = |all: &[zone::Header]| {
        let all = all.iter();
        all.map(|of| (of.name.to_string(), units(&of.value)))
            .collect()
    };
    let head = &of.head;
    Entry {
        number: of.number,
        address: of.address.to_string(),
        headers: headers(&of.headers),
        head: Reply {
            url: head.address.to_string(),
            status: u16::try_from(head.status).expect("a status has three digits"),
            status_text: units(&head.status_text),
            headers: headers(&head.headers),
            redirected: head.redirected,
            kind: match head.kind {
                zone::Kind::Basic => Filter::Basic,
                zone::Kind::Cors => Filter::Cors,
                zone::Kind::Default => Filter::Default,
                zone::Kind::Error => Filter::Error,
                zone::Kind::Opaque => Filter::Opaque,
                zone::Kind::OpaqueRedirect => Filter::OpaqueRedirect,
            },
            ..Reply::default()
        },
        has_body: of.has_body,
    }
}

pub fn change(of: &zone::Change) -> Change {
    match of {
        zone::Change::Opens { cache, name } => Change::Opens {
            cache: *cache,
            name: name.to_string(),
        },
        zone::Change::Deletes { cache } => Change::Deletes { cache: *cache },
        zone::Change::Puts {
            cache,
            gone,
            entries,
        } => Change::Puts {
            cache: *cache,
            gone: gone.to_vec(),
            entries: entries.iter().map(entry).collect(),
        },
        zone::Change::TakesOut { cache, entries } => Change::TakesOut {
            cache: *cache,
            entries: entries.to_vec(),
        },
        zone::Change::Ends => Change::Ends,
    }
}
