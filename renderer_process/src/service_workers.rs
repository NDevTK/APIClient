//! Service workers, between the messages of the zone (`apiclient_messages::service_workers`) and the terms of the page.

use crate::caches::head;
use crate::requests::{bytes, units};
use apiclient_messages::routes;
use apiclient_messages::service_workers as zone;
use apiclient_messages::timing;
use apiclient_messages::visit::NavigationType;
use apiclient_messages::{Bytes, Cache, Credentials, List, Mode, Policy, Redirect, Request, Str};
use renderer_solver::service_workers::does::{
    AHEAD, Asked, Beside, Change, Client, Condition, Does, Done, Error, Event, Handles, How, Of,
    Registration, Route, Runs, Says, Source, State, Worker,
};

/// By the place of each in `VIA_CACHE`.
const VIA_CACHE: [zone::ViaCache; 3] = [
    zone::ViaCache::Imports,
    zone::ViaCache::All,
    zone::ViaCache::None,
];

/// By the place of each in `does::KINDS`.
const KINDS: [zone::Kind; 3] = [
    zone::Kind::Window,
    zone::Kind::Worker,
    zone::Kind::SharedWorker,
];

const _: () = assert!(AHEAD as usize == zone::AHEAD);

pub fn does(of: &Does) -> Option<zone::Does> {
    Some(match of {
        Does::Finds => zone::Does::Finds,
        Does::Registers {
            address,
            scope,
            is_module,
            via_cache,
        } => zone::Does::Registers {
            address: Str::new(&address[..])?,
            scope: Str::new(&scope[..])?,
            is_module: *is_module,
            via_cache: VIA_CACHE[usize::from(*via_cache)],
        },
        Does::Updates(registration) => zone::Does::Updates {
            registration: *registration,
        },
        Does::Unregisters(registration) => zone::Does::Unregisters {
            registration: *registration,
        },
        Does::Preloads(registration, is_enabled) => zone::Does::Preloads {
            registration: *registration,
            is_enabled: *is_enabled,
        },
        Does::SetsPreload(registration, value) => zone::Does::SetsPreload {
            registration: *registration,
            value: Bytes::new(bytes(value))?,
        },
        Does::SkipsWaiting => zone::Does::SkipsWaiting,
        Does::Claims => zone::Does::Claims,
        Does::Names(client) => zone::Does::Names {
            client: Str::new(&client[..])?,
        },
        Does::Navigates(client, address) => zone::Does::Navigates {
            client: Str::new(&client[..])?,
            address: Str::new(&address[..])?,
        },
        Does::Routes(all) => {
            let all: Option<Vec<routes::Route>> = all.iter().map(route).collect();
            zone::Does::Routes {
                routes: List::new(all?)?,
            }
        }
        Does::Matches(kind, is_of_all) => zone::Does::Matches {
            kind: kind.map(|kind| KINDS[usize::from(kind)]),
            is_of_all: *is_of_all,
        },
    })
}

fn route(of: &Route) -> Option<routes::Route> {
    let part = |of: &Condition| {
        Some(match of {
            Condition::Or(count) => routes::Condition::Or { count: *count },
            Condition::Not => routes::Condition::Not,
            Condition::Is(of) => {
                let pattern = match &of.pattern {
                    None => None,
                    Some((parts, ignores_case)) => {
                        let part = |i: usize| Str::new(&parts[i][..]);
                        Some(routes::Pattern {
                            protocol: part(0)?,
                            username: part(1)?,
                            password: part(2)?,
                            hostname: part(3)?,
                            port: part(4)?,
                            pathname: part(5)?,
                            search: part(6)?,
                            hash: part(7)?,
                            ignores_case: *ignores_case,
                        })
                    }
                };
                let mode = of.mode.as_ref().map(|mode| match &mode[..] {
                    "navigate" => Mode::Navigate,
                    "same-origin" => Mode::SameOrigin,
                    "no-cors" => Mode::NoCors,
                    _ => Mode::Cors,
                });
                let is = routes::Is {
                    pattern,
                    // One that is longer is none that a request has.
                    method: of.method.as_ref().map(|of| Str::cut(of)),
                    mode,
                    destination: of.destination.as_ref().map(|of| Str::cut(of)),
                    runs: of.runs,
                };
                routes::Condition::Is { is: Box::new(is) }
            }
        })
    };
    let parts: Option<Vec<routes::Condition>> = of.condition.iter().map(part).collect();
    let source = match &of.source {
        Source::Cache(name) => routes::Source::Cache {
            name: Str::new(&name[..])?,
        },
        Source::Is(word) => routes::Source::Is {
            kind: match &word[..] {
                "cache" => timing::Source::Cache,
                "fetch-event" => timing::Source::FetchEvent,
                "network" => timing::Source::Network,
                _ => timing::Source::Race,
            },
        },
    };
    Some(routes::Route {
        condition: List::new(parts?)?,
        source,
    })
}

/// The request of the event of this number is sent beside it.
pub fn goes_ahead(number: u32) -> zone::Does {
    zone::Does::Ahead { number }
}

fn state(of: zone::State) -> State {
    match of {
        zone::State::Installing => State::Installing,
        zone::State::Installed => State::Installed,
        zone::State::Activating => State::Activating,
        zone::State::Activated => State::Activated,
        zone::State::Redundant => State::Redundant,
        zone::State::Parsed => State::Parsed,
    }
}

pub fn client(of: &zone::Client) -> Client {
    let kind = KINDS.iter().position(|is| *is == of.kind);
    Client {
        id: of.id.to_string(),
        address: of.address.to_string(),
        kind: kind.expect("each is there") as u8,
        is_nested: of.is_nested,
        is_hidden: of.is_hidden,
        is_focused: of.is_focused,
    }
}

pub fn worker(of: &zone::Worker) -> Worker {
    Worker {
        number: of.number,
        address: of.address.to_string(),
        state: state(of.state),
    }
}

pub fn registration(of: &zone::Registration) -> Registration {
    let via_cache = VIA_CACHE.iter().position(|is| *is == of.via_cache);
    let workers = [&of.installing, &of.waiting, &of.active];
    Registration {
        number: of.number,
        scope: of.scope.to_string(),
        via_cache: via_cache.expect("each is there") as u8,
        workers: workers.map(|of| of.as_ref().map(worker)),
        preloads: of.preload.is_enabled,
        preload: units(&of.preload.value),
    }
}

pub fn runs(of: &zone::Runs) -> Runs {
    Runs {
        worker: worker(&of.worker),
        is_module: of.is_module,
        registration: registration(&of.registration),
    }
}

pub fn done(of: &zone::Done) -> Done {
    match of {
        zone::Done::Found { registrations } => {
            Done::Found(registrations.iter().map(registration).collect())
        }
        zone::Done::Has {
            registration,
            answer,
        } => Done::Has(*registration, *answer),
        zone::Done::Did { is } => Done::Did(*is),
        zone::Done::Fails { error, why } => {
            let error = match error {
                zone::Error::Type => Error::Type,
                zone::Error::Security => Error::Security,
                zone::Error::Abort => Error::Abort,
                zone::Error::InvalidState => Error::InvalidState,
                zone::Error::NotFound => Error::NotFound,
            };
            Done::Fails(error, why.to_string())
        }
        zone::Done::Apart => Done::Apart,
        zone::Done::Are { clients } => Done::Are(clients.iter().map(client).collect()),
    }
}

pub fn change(of: &zone::Change) -> Change {
    match of {
        zone::Change::Is { registration: of } => Change::Is(registration(of)),
        zone::Change::Finds { registration } => Change::Finds(*registration),
        zone::Change::Answered { answer } => Change::Answered(*answer),
        zone::Change::State { worker, state: of } => Change::State(*worker, state(*of)),
        zone::Change::Goes { registration } => Change::Goes(*registration),
        zone::Change::Serves { registration } => Change::Serves(*registration),
        zone::Change::Claims {
            registration: of,
            to,
        } => Change::Claims(registration(of), to.0),
    }
}

fn asked(of: zone::Asked) -> Asked {
    let headers = of.headers.iter();
    Asked {
        method: of.method.to_string(),
        address: of.address.to_string(),
        headers: headers
            .map(|of| (of.name.to_string(), units(&of.value)))
            .collect(),
        body: of.body.map(|body| body.to_vec()),
        destination: of.destination.to_string(),
        how: How {
            mode: match of.mode {
                Mode::Navigate => How::NAVIGATE,
                Mode::SameOrigin => How::SAME_ORIGIN,
                Mode::NoCors => How::NO_CORS,
                Mode::Cors => How::CORS,
                Mode::WebSocket => unreachable!("no worker has the request of a socket"),
            },
            credentials: match of.credentials {
                Credentials::Omit => 0,
                Credentials::SameOrigin => 1,
                Credentials::Include => 2,
            },
            cache: match of.cache {
                Cache::Default => 0,
                Cache::NoStore => 1,
                Cache::Reload => 2,
                Cache::NoCache => 3,
                Cache::ForceCache => 4,
                Cache::OnlyIfCached => 5,
            },
            redirect: match of.redirect {
                Redirect::Follow => How::FOLLOW,
                Redirect::Error => 1,
                Redirect::Manual => How::MANUAL,
            },
        },
        referrer: of.referrer.to_string(),
        policy: match of.policy {
            Policy::Unstated => "",
            Policy::NoReferrer => "no-referrer",
            Policy::NoReferrerWhenDowngrade => "no-referrer-when-downgrade",
            Policy::SameOrigin => "same-origin",
            Policy::Origin => "origin",
            Policy::StrictOrigin => "strict-origin",
            Policy::OriginWhenCrossOrigin => "origin-when-cross-origin",
            Policy::StrictOriginWhenCrossOrigin => "strict-origin-when-cross-origin",
            Policy::UnsafeUrl => "unsafe-url",
        },
        integrity: of.integrity.to_string(),
        navigation: match of.goes {
            NavigationType::Navigates => 0,
            NavigationType::Reloads => 1,
            NavigationType::Traverses => 2,
        },
        keepalive: of.keepalive,
    }
}

pub fn event(of: zone::Event) -> Event {
    match of {
        zone::Event::Installs { number } => Event::Installs(number),
        zone::Event::Activates { number } => Event::Activates(number),
        zone::Event::Fetches {
            number,
            asked: of,
            client,
            resulting,
            beside,
        } => Event::Fetches {
            beside: beside.map(|of| match of {
                zone::Beside::Preload => Beside::Preload,
                zone::Beside::Race => Beside::Race,
            }),
            number,
            asked: Box::new(asked(*of)),
            client: client.to_string(),
            resulting: resulting.to_string(),
        },
        zone::Event::Takes { number, bytes } => Event::Takes(number, bytes),
        zone::Event::Drops { number } => Event::Drops(number),
    }
}

/// `number`: as for `caches::does`. A response that no message holds is none.
pub fn says(of: Says, number: impl Fn(u32) -> Option<Request>) -> Option<zone::Says> {
    Some(match of {
        Says::Runs(is_good, handles) => {
            let Handles {
                install,
                activate,
                fetch,
                message,
            } = handles;
            let handles = zone::Handles {
                install,
                activate,
                fetch,
                is_empty: false,
                message,
            };
            zone::Says::Runs { is_good, handles }
        }
        Says::Fails => zone::Says::Fails,
        Says::Ends(number, is_good) => zone::Says::Ends { number, is_good },
        Says::Passes(number, is_prevented) => zone::Says::Passes {
            number,
            is_prevented,
        },
        Says::Answers(event, of, has_body) => {
            let of = match of {
                Of::Reply(request) => number(request).map(|request| zone::Of::Reply { request }),
                Of::Entry(entry) => Some(zone::Of::Entry { entry }),
                Of::Made(of) => head(&of).map(|head| zone::Of::Made { head }),
            };
            match of {
                Some(of) => zone::Says::Answers {
                    number: event,
                    of,
                    has_body,
                },
                None => zone::Says::FailsFor { number: event },
            }
        }
        Says::Body(number, bytes) => zone::Says::Body {
            number,
            bytes: Bytes::new(bytes)?,
        },
        Says::Whole(number, is_good) => zone::Says::Whole { number, is_good },
        Says::FailsFor(number) => zone::Says::FailsFor { number },
    })
}
