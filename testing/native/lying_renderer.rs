//! The host against a renderer that says what it may not, or what crosses an answer. This program stands in the renderer's place beside the host's own
//! and its network process: the page's address says which lie the visit's renderer tells. A lie ends that renderer and nothing else, and what
//! crossed changes nothing. The renderer's next request shows the one, and the host's record of its end the other. What the browser
//! does by a key that a page left it is asked of one that holds the key back.

// The others that use it need more of it.
#[allow(dead_code)]
#[path = "hosts.rs"]
mod hosts;

use apiclient_messages::caches::{Does, Head, Kind, New, Of};
use apiclient_messages::databases;
use apiclient_messages::films::{self, Clock, Film, Shot, Stretch};
use apiclient_messages::locks;
use apiclient_messages::own::Own;
use apiclient_messages::picture::{
    Area, Backdrop, Cut, Embed, Frame, Ground, Group, Held, Layer, Number, Scroller, Step, Sticky,
    Tile, Whose,
};
use apiclient_messages::ports::{Goes, Port};
use apiclient_messages::records::{Long, Question, What};
use apiclient_messages::service_workers;
use apiclient_messages::sockets::Says;
use apiclient_messages::standing::{self, Connects, Script, Stands};
use apiclient_messages::streams::Wants;
use apiclient_messages::visit::{
    Act as PointerAct, Delta, Did, Disposition, Header, How, Input, Menu, Opens, Owner, Place,
    Size, Target, Zoom,
};
use apiclient_messages::windows::{Change, Event, Navigable, Post, Proposed, To};
use apiclient_messages::{
    AddressSpace, Bytes, Cache, Client, Credentials, Destination, Document, FrameOf, List, Mode,
    Paths, Policy, Reader, Redirect, Request, Str, ToHost, ToRenderer, Waits, Way, frame,
};
use apiclient_net_stack::websockets::websocket_basic_handshake_stream::compute_sec_websocket_accept;
use apiclient_sandbox::{Channel, Role, lockdown};
use hosts::{Asked, Has, Host, Programs, Seen, Sends, Server, all, is_renderer};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PAGE: Document = Document(1);

/// What a renderer does in a row.
enum Act {
    Asks(Box<ToHost>),
    /// It waits for the last message of the answer to this request.
    Hears(u32),
    /// Its process ends.
    Ends,
}

use Act::{Asks, Ends, Hears};

fn asks(message: ToHost) -> Act {
    Asks(Box::new(message))
}

/// An address of the test's server, or of another origin there.
fn ask(request: u32, address: &str) -> ToHost {
    ToHost::Ask {
        document: PAGE,
        client: Client::Itself,
        request: Request(request),
        way: Way {
            forced: false,
            pinned: false,
        },
        at: 0,
        method: Str::new("GET").expect("short"),
        address: Str::new(address).expect("short"),
        mode: Mode::NoCors,
        credentials: Credentials::Omit,
        cache: Cache::NoStore,
        redirect: Redirect::Follow,
        destination: Destination::Image,
        by: None,
        policy: Policy::Unstated,
        referrer: None,
        is_prefetch: false,
        keepalive: false,
        target: None,
        frame: None,
        integrity: Str::new("").expect("short"),
        guards: 0,
        headers: 0,
        bytes: None,
        wants: Wants::Whole,
    }
}

/// The same as another kind of request.
fn with(mut message: ToHost, does: impl FnOnce(&mut ToHost)) -> ToHost {
    does(&mut message);
    message
}

/// It asks this of the zone itself, one behind the other, and hears of each.
fn asks_own(all: Vec<Own>) -> Vec<Act> {
    let all = (1..).zip(all);
    all.flat_map(|(at, own)| stays(at, &own.bytes(), true))
        .collect()
}

/// It asks in these words, and hears of it where `is_heard`.
fn stays(request: u32, words: &[u8], is_heard: bool) -> Vec<Act> {
    let ask = with(ask(request, "about:caches"), |message| {
        if let ToHost::Ask {
            destination, bytes, ..
        } = message
        {
            *destination = Destination::Own;
            *bytes = Some(words.len() as u32);
        }
    });
    let request = Request(request);
    let bytes = Bytes::new(words).expect("short");
    let heard = is_heard.then_some(Hears(request.0));
    let says = [asks(ask), asks(ToHost::AskBytes { request, bytes })];
    says.into_iter().chain(heard).collect()
}

/// What it has service workers do, of which it is none and has none, at this address.
fn serves(script: &str, far: &str) -> Vec<Act> {
    use apiclient_messages::routes::{Condition, Route, Source};
    use service_workers::{Does, Kind, ViaCache};
    let address = |of: &str| Str::new(of).expect("short");
    let registers = |script: &str, scope: &str| Does::Registers {
        address: address(script),
        scope: address(scope),
        is_module: false,
        via_cache: ViaCache::Imports,
    };
    let client = || Str::new("x").expect("short");
    let route = Route {
        condition: List::new(vec![Condition::Not, Condition::Or { count: 9 }]).expect("two"),
        source: Source::Cache { name: Str::cut("") },
    };
    let all = [
        Does::Finds,
        registers(far, script),
        registers(script, far),
        registers("x", "x"),
        registers("data:text/javascript,1", script),
        registers(script, script),
        Does::Updates { registration: 7 },
        Does::Unregisters { registration: 7 },
        Does::Preloads {
            registration: 7,
            is_enabled: true,
        },
        Does::SetsPreload {
            registration: 7,
            value: Bytes::new(*b"a\r\nb: c").expect("short"),
        },
        Does::SkipsWaiting,
        Does::Claims,
        Does::Names { client: client() },
        Does::Matches {
            kind: Some(Kind::Window),
            is_of_all: true,
        },
        Does::Navigates {
            client: client(),
            address: address(far),
        },
        Does::Routes {
            routes: List::new(vec![route]).expect("one"),
        },
    ];
    asks_own(all.map(|does| Own::Workers { does }).into())
}

/// What a page may not do to its databases: at a turn that is not its own, of a transaction that has no stores, and of stores that are not there.
fn does_to_databases() -> Vec<Act> {
    use databases::{Commit, Does, Entry, Store};
    fn name<const N: usize>() -> Bytes<N> {
        Bytes::new(*b"d").expect("short")
    }
    let entry = || Entry {
        key: Bytes::new(*b"?").expect("short"),
        beside: List::new(Vec::new()).expect("none"),
        value: Bytes::new([9; 99]).expect("short"),
    };
    let commits = |number, stores: &[u32]| {
        let store = |number: &u32| Store {
            number: *number,
            head: None,
            next: u64::MAX,
            is_cleared: true,
            gone: List::new(vec![name(), name()]).expect("few"),
            entries: List::new(vec![entry(), entry()]).expect("few"),
        };
        Does::Commits {
            name: name(),
            number,
            commit: Commit {
                version: u64::MAX,
                last: 0,
                gone: List::new(vec![1, 1]).expect("few"),
                stores: List::new(stores.iter().map(store).collect()).expect("few"),
            },
        }
    };
    let comes = |reads| Does::Comes {
        name: name(),
        reads,
    };
    let (told, holds) = ([7, 1].map(|turn| (name(), turn)), true);
    let [other, mine] = told;
    let tells = |(name, turn): (databases::Units, u32)| Does::Tells {
        name,
        turn,
        old: 9,
        new: 0,
    };
    let all = [
        Does::Lists,
        comes(true),
        tells(other.clone()),
        Does::Waits {
            name: name(),
            turn: 7,
        },
        tells(mine.clone()),
        commits(0, &[1, 1, 2]),
        commits(5, &[1]),
        Does::Locks {
            name: name(),
            number: 5,
            stores: List::new(vec![1, 1]).expect("few"),
            writes: true,
        },
        commits(5, &[2]),
        Does::Unlocks {
            name: name(),
            number: 8,
        },
        Does::Heard {
            name: name(),
            turn: 4,
            holds,
        },
        Does::Closes { name: name() },
        Does::Leaves {
            name: name(),
            turn: 9,
            holds,
        },
        Does::Leaves {
            name: mine.0,
            turn: mine.1,
            holds,
        },
        comes(false),
        comes_of_another(),
    ];
    asks_own(all.map(|does| Own::Databases { does }).into())
}

/// Locks that it asks for twice, shares as it steals, or gives back though it has none.
fn asks_for_locks() -> Vec<Act> {
    use locks::{Does, How};
    let asks = |number, is_exclusive, how| Does::Asks {
        number,
        name: Bytes::new(*b"abc").expect("short"),
        is_exclusive,
        how,
    };
    let all = [
        Does::Ends { number: 1 },
        asks(1, true, How::Waits),
        asks(1, false, How::Steals),
        asks(2, false, How::Steals),
        asks(3, true, How::IfFree),
        Does::Lists,
        Does::Ends { number: 1 },
        Does::Ends { number: 2 },
        Does::Ends { number: 2 },
    ];
    asks_own(all.map(|does| Own::Locks { does }).into())
}

/// Films that are not there, of an answer that is none, and one whose pieces have other bytes than it says and stand in no order.
fn films() -> Vec<Act> {
    let most = u32::MAX;
    let says = |film: u32, does: films::Does| {
        asks(ToHost::Film {
            document: PAGE,
            film: Film(film),
            does,
        })
    };
    let shot = Shot {
        shown: i64::MIN,
        duration: i64::MAX,
        length: most,
        is_sync: false,
    };
    let stretch = |piece: u32, from: u32, to: u32| Stretch { piece, from, to };
    let line = vec![stretch(9, 0, most), stretch(1, 2, 0), stretch(1, 0, most)];
    let clock = Clock {
        since: most,
        at: u64::MAX,
        end: 0,
        rate: Number(f32::MIN),
        loud: Number(f32::MAX),
        is_shifted: true,
    };
    let request = Request(1);
    let bytes = || Bytes::new(vec![0xFF; 5000]).expect("short");
    let line_goes_on = || {
        says(
            3,
            films::Does::Line {
                of: films::Kind::Sound,
                stretches: List::new(vec![stretch(2, 0, 1); films::Does::SHOTS]).expect("short"),
                is_last: false,
            },
        )
    };
    // Each of these is one more for as long as it is said.
    let ends =
        (10..2000).flat_map(|of| [says(of, films::Does::Opens), says(of, films::Does::Ends)]);
    let pieces = (0..2000).flat_map(|piece| {
        let shots = List::new(vec![shot; usize::from(piece % 2 == 0)]).expect("short");
        let named = films::Does::Shots {
            of: films::Kind::Sound,
            piece,
            head: 0,
            shots,
        };
        let bytes = Bytes::new(vec![]).expect("short");
        let other = films::Does::Bytes {
            of: films::Kind::Sound,
            piece: most - piece,
            bytes,
        };
        [says(3, named), says(3, other)]
    });
    let sizes = [(0, 0), (most, most), (1, most), (1920, 1080)];
    let shows = (0..400).map(|i| {
        let (width, height) = sizes[i % 4];
        let does = films::Does::Shows {
            at: u64::MAX - i as u64,
            size: Size { width, height },
        };
        says([2, 3, 4999][i % 3], does)
    });
    let more = ends.chain([says(3, films::Does::Opens)]).chain(pieces);
    let more = more.chain(shows);
    let more = more.chain((0..200).map(|_| line_goes_on()));
    let all = vec![
        says(1, films::Does::Ends),
        says(1, films::Does::Goes { clock }),
        says(1, films::Does::File { request }),
        says(2, films::Does::Opens),
        says(2, films::Does::Opens),
        says(
            2,
            films::Does::Head {
                of: films::Kind::Sound,
                coding: films::Coding::Other,
                head: most,
                record: bytes(),
            },
        ),
        says(
            2,
            films::Does::Shots {
                of: films::Kind::Pictures,
                piece: 1,
                head: most,
                shots: List::new(vec![shot; films::Does::SHOTS]).expect("short"),
            },
        ),
        says(
            2,
            films::Does::Bytes {
                of: films::Kind::Sound,
                piece: 7,
                bytes: bytes(),
            },
        ),
        says(
            2,
            films::Does::Line {
                of: films::Kind::Sound,
                stretches: List::new(line).expect("short"),
                is_last: true,
            },
        ),
        says(2, films::Does::Goes { clock }),
        says(
            2,
            films::Does::Part {
                bytes: bytes(),
                is_last: true,
            },
        ),
    ];
    all.into_iter().chain(more).collect()
}

/// A second database, whose name is half a unit.
fn comes_of_another() -> databases::Does {
    databases::Does::Comes {
        name: Bytes::new(*b"abc").expect("short"),
        reads: true,
    }
}

/// Words of a service worker, which it is not, and messages to workers, clients and channels that are not there.
fn speaks_as_a_service() -> Vec<Act> {
    use service_workers::{Of, Says};
    let (number, is_good) = (1, true);
    let of = Of::Reply {
        request: Request(9),
    };
    let bytes = Bytes::new(*b"abc").expect("short");
    let says = [
        Says::Fails,
        Says::Ends { number, is_good },
        Says::Answers {
            number,
            of,
            has_body: true,
        },
        Says::Body { number, bytes },
        Says::Whole { number, is_good },
        Says::FailsFor { number },
    ];
    let says = says.map(|says| Did::Service { says });
    let from = Navigable(7);
    let to = [
        To::Worker { from, worker: 0 },
        To::Worker { from, worker: 7 },
        To::Client {
            client: Str::new("").expect("none"),
        },
        To::Channel {
            from,
            name: Str::new("").expect("none"),
        },
    ];
    let posts = to.map(|to| Did::Posts {
        post: Post {
            to,
            ports: List::new(vec![Goes {
                port: Port(9),
                is_new: false,
                heard: 0,
            }])
            .expect("one"),
            value: Bytes::new(*b"abc").expect("short"),
            came: 9,
        },
    });
    let all = says.into_iter().chain(posts);
    all.map(|did| asks(did_of(did))).collect()
}

/// Something that a page may do to a cache which is not there, with a reply that nobody gave it, and with what it made and calls a server's.
fn keeps_what_is_not_there() -> Vec<Act> {
    let new = |of| New {
        address: Str::new("https://a.test/").expect("short"),
        headers: List::new(Vec::new()).expect("none"),
        of,
        body: None,
    };
    let made = Of::Made {
        head: Head {
            kind: Kind::Opaque,
            address: Str::new("https://b.test/").expect("short"),
            redirected: false,
            status: 70000,
            status_text: Bytes::new(Vec::new()).expect("none"),
            headers: List::new(Vec::new()).expect("none"),
        },
    };
    let request = Request(77);
    let puts = |cache, of| Does::Puts {
        cache,
        entries: List::new(vec![new(of)]).expect("one"),
    };
    let name = Str::new("v").expect("short");
    let entries = List::new(vec![5, 5]).expect("two");
    let all = [
        Does::Finds,
        Does::Opens { name },
        puts(1, Of::Reply { request }),
        puts(1, Of::Entry { entry: 9 }),
        puts(1, made),
        puts(8, Of::Entry { entry: 1 }),
        Does::Deletes { cache: 8 },
        Does::TakesOut { cache: 1, entries },
        Does::Reads { entry: 9 },
    ];
    asks_own(all.map(|does| Own::Caches { does }).into())
}

fn for_frame(message: ToHost) -> ToHost {
    with(message, |message| {
        if let ToHost::Ask {
            destination,
            mode,
            frame,
            ..
        } = message
        {
            let empty = || Str::new("").expect("short");
            (*destination, *mode) = (Destination::Frame, Mode::Navigate);
            *frame = Some(FrameOf {
                window: Navigable(1),
                name: empty(),
                sandbox: 0,
                allow: Str::new("").expect("short"),
                allows_full_screen: true,
                declared: Str::new("").expect("short"),
                replaces: true,
                goes: 0,
            });
        }
    })
}

fn enters() -> Act {
    asks(hosts::enters(PAGE, Navigable(1)))
}

fn in_window(window: Navigable, message: ToHost) -> ToHost {
    with(message, |message| {
        if let ToHost::Ask {
            frame: Some(frame), ..
        } = message
        {
            frame.window = window;
        }
    })
}

fn for_socket(message: ToHost) -> ToHost {
    with(message, |message| {
        if let ToHost::Ask {
            destination, mode, ..
        } = message
        {
            (*destination, *mode) = (Destination::Socket, Mode::WebSocket);
        }
    })
}

fn for_script(message: ToHost) -> ToHost {
    with(message, |message| {
        if let ToHost::Ask {
            destination,
            mode,
            wants,
            ..
        } = message
        {
            (*destination, *mode) = (Destination::None, Mode::Cors);
            *wants = Wants::Pieces;
        }
    })
}

/// A request to another origin for a page behind a lie, which that never hears of. `says`: what it is beside a GET for an image.
fn crosses(own: &str, headers: &[(&str, &str)], says: impl FnOnce(&mut Shape<'_>)) -> Vec<Act> {
    let far = own.replace("localhost", "far.test");
    let mut message = ask(1, &format!("{far}behind"));
    let ToHost::Ask {
        method,
        mode,
        credentials,
        cache,
        destination,
        is_prefetch,
        target,
        headers: count,
        ..
    } = &mut message
    else {
        unreachable!("it was just made");
    };
    *count = headers.len() as u32;
    *credentials = Credentials::Include;
    says(&mut Shape {
        method,
        mode,
        cache,
        destination,
        is_prefetch,
        target,
    });
    let headers = headers.iter().map(|(name, value)| {
        asks(ToHost::AskHeader {
            request: Request(1),
            name: Str::new(*name).expect("short"),
            value: Bytes::new(value.as_bytes()).expect("short"),
        })
    });
    let headers: Vec<Act> = headers.collect();
    [asks(message)].into_iter().chain(headers).collect()
}

/// A navigation to another origin.
fn leaves(own: &str, method: &str, headers: &[(&str, &str)]) -> Vec<Act> {
    let headers = headers.iter().map(|(name, value)| Header {
        name: Str::new(*name).expect("it is short"),
        value: Str::new(*value).expect("it is short"),
    });
    let far = own.replace("localhost", "far.test");
    let to = Target {
        method: Str::new(method).expect("it is short"),
        headers: List::new(headers.collect()).expect("it is short"),
        ..to(&format!("{far}behind"))
    };
    vec![asks(did_of(Did::Leaves { to }))]
}

/// Where a link leads.
fn to(address: &str) -> Target {
    let short = |text: &str| Str::new(text).expect("it is short");
    Target {
        method: Str::new("GET").expect("it is short"),
        address: short(address),
        headers: none(),
        body: None,
        replaces: false,
        window: short(""),
        policy: Str::new("").expect("it is short"),
        download: None,
        stands: Disposition::Front,
        popup: None,
        other: None,
        is_of_link: false,
        is_of_form: false,
    }
}

fn did_of(did: Did) -> ToHost {
    let bytes = Long::Did { at: 0, did }.bytes().expect("it is short");
    ToHost::Part {
        document: PAGE,
        bytes: Bytes::new(bytes).expect("it is short"),
        last: true,
    }
}

fn none<T, const N: usize>() -> List<T, N> {
    List::new(Vec::new()).expect("it is short")
}

/// A picture of the page with nothing in it, by its number.
fn drawn(number: u32) -> ToHost {
    ToHost::Drawn {
        document: PAGE,
        frame: Frame {
            number,
            at: 0,
            width: 1000,
            height: 1000,
            left: 0,
            top: 0,
            wheels: 0,
            across: 0,
            down: 0,
            thumb: 0,
            track: 0,
            bars: None,
            holds: none(),
            writes: None,
            lines: List::new(Vec::new()).expect("none"),
            letters: List::new(Vec::new()).expect("none"),
            ground: 0,
            scrollers: none(),
            stickies: none(),
            layers: none(),
            tiles: none(),
            backdrops: none(),
            embeds: none(),
            map: None,
            groups: none(),
        },
    }
}

struct Shape<'a> {
    method: &'a mut Str<256>,
    mode: &'a mut Mode,
    cache: &'a mut Cache,
    destination: &'a mut Destination,
    is_prefetch: &'a mut bool,
    target: &'a mut Option<AddressSpace>,
}

/// With so many guards, of which it says these.
fn guarded(message: ToHost, count: u32, says: &[&str]) -> Vec<Act> {
    let message = with(message, |message| {
        if let ToHost::Ask { guards, .. } = message {
            *guards = count;
        }
    });
    let guards = says.iter().map(|words| {
        asks(ToHost::AskGuard {
            request: Request(1),
            is_enforced: true,
            own: Str::new("null").expect("short"),
            words: Str::new(*words).expect("short"),
        })
    });
    std::iter::once(asks(message)).chain(guards).collect()
}

/// It has made this document for a frame.
fn stands(window: Navigable, address: &str) -> Act {
    asks(did_of(Did::FrameStands {
        window,
        address: Str::new(address).expect("it is short"),
        text: Bytes::new(Vec::new()).expect("it is short"),
        replaces: false,
    }))
}

fn cancel(request: u32) -> Act {
    let request = Request(request);
    asks(ToHost::Cancel { request })
}

fn taken(request: u32, bytes: u32) -> Act {
    let request = Request(request);
    asks(ToHost::Taken { request, bytes })
}

fn says(request: u32, says: Says) -> Act {
    let request = Request(request);
    asks(ToHost::Socket { request, says })
}

fn piece() -> Says {
    Says::Piece {
        is_text: true,
        bytes: Bytes::new(*b"abc").expect("short"),
        last: true,
    }
}

/// As the document that the zone numbers behind the page's own.
fn by_next(mut message: ToHost) -> Act {
    match &mut message {
        ToHost::Ask { document, .. } | ToHost::Part { document, .. } => *document = Document(2),
        _ => unreachable!("no other is said here"),
    }
    asks(message)
}

/// A cookie, whichever host it is for.
fn sets_cookie() -> ToHost {
    let cookie = Str::new("a=1; Path=/").expect("it is short");
    did_of(Did::Cookie { cookie })
}

/// It makes a SharedWorker of this address, whose port is one that the zone gave, or not.
fn connects(address: &str, script: Option<Script>, port: Goes) -> ToHost {
    let worker = Stands {
        address: Str::new(address).expect("it is short"),
        name: Str::new("").expect("none"),
        is_module: false,
        credentials: Credentials::Include,
        is_without_same_site: false,
        extended_lifetime: true,
        policies: List::new(Vec::new()).expect("none"),
        script,
    };
    did_of(Did::Connects {
        to: Connects { worker, port },
    })
}

/// Workers that it may not have, one with a port that is none, and words of a worker that it is not.
fn connects_what_it_may_not(own: &str, far: &str) -> Vec<Act> {
    let port = |port, is_new| Goes {
        port: Port(port),
        is_new,
        heard: 7,
    };
    let script = Script {
        kind: Str::new("text/javascript").expect("short"),
        bytes: Bytes::new(*b"close()").expect("short"),
    };
    let said = [
        connects(far, None, port(1, true)),
        connects(own, Some(script), port(2, true)),
        connects(&format!("blob:{own}"), None, port(3, true)),
        connects("x", None, port(4, true)),
        connects(own, None, port(5, false)),
        connects(own, None, port(u32::MAX, true)),
        did_of(Did::Worker {
            does: standing::Does::Fails,
        }),
        did_of(Did::Worker {
            does: standing::Does::Closes,
        }),
    ];
    let behind = [asks(ask(1, own)), Hears(1)];
    said.into_iter().map(asks).chain(behind).collect()
}

struct Lie {
    what: &'static str,
    /// Whether the renderer goes on behind it. Of a solver's, whether the visit does.
    goes_on: bool,
    /// Whether the page's solver tells it.
    is_solvers: bool,
    acts: Vec<Act>,
}

/// What stands before the first `Hears` goes in one write, so the host reads it at once. `own`: the origin of the page.
fn lies(own: &str) -> Vec<Lie> {
    let own = |path: &str| format!("{own}/{path}");
    let far = "http://far.test/";
    let socket = |request| asks(for_socket(ask(request, "ws://a.test/")));
    let of_visits = [
        ("nothing", true, vec![]),
        (
            "gives up a frame that is elsewhere",
            true,
            vec![enters(), asks(for_frame(ask(1, far))), cancel(1)],
        ),
        (
            "has a document for a window that is not there",
            true,
            vec![asks(for_frame(ask(1, &own("behind"))))],
        ),
        (
            "has one for its own window as if a frame had it",
            true,
            vec![asks(in_window(
                Navigable::OWN,
                for_frame(ask(1, &own("behind"))),
            ))],
        ),
        (
            "has one for a window around it",
            true,
            vec![asks(in_window(
                Navigable(Navigable::OTHERS),
                for_frame(ask(1, &own("behind"))),
            ))],
        ),
        (
            "gives up what was answered",
            true,
            vec![asks(ask(1, &own("a"))), Hears(1), cancel(1)],
        ),
        (
            "gives up twice",
            true,
            vec![asks(ask(1, &own("a"))), cancel(1), cancel(1)],
        ),
        (
            "makes a document for a window that is not there",
            true,
            vec![stands(Navigable(5), "about:blank")],
        ),
        (
            "makes one for its own window as if a frame had it",
            true,
            vec![stands(Navigable::OWN, "about:blank")],
        ),
        (
            "makes one that a server has",
            false,
            vec![enters(), stands(Navigable(1), far)],
        ),
        ("gives up what it never asked", false, vec![cancel(7)]),
        (
            "leaves a number out",
            false,
            vec![asks(ask(2, &own("behind")))],
        ),
        (
            "gives up a socket as a request",
            false,
            vec![socket(1), cancel(1)],
        ),
        ("says of films what none is", true, films()),
        (
            "gives up a frame that it does not show",
            false,
            vec![asks(ToHost::FrameGone {
                document: PAGE,
                request: Request(1),
            })],
        ),
        ("takes what it never asked", false, vec![taken(3, 1)]),
        (
            "takes before anything came",
            false,
            vec![asks(for_script(ask(1, &own("slow")))), taken(1, 1)],
        ),
        (
            "takes more than came",
            false,
            vec![
                asks(for_script(ask(1, &own("slow")))),
                Hears(0),
                taken(1, 1 << 20),
            ],
        ),
        (
            "takes behind the end",
            true,
            vec![asks(for_script(ask(1, &own("a")))), Hears(1), taken(1, 3)],
        ),
        (
            "speaks on a socket that it never asked for",
            false,
            vec![says(9, piece())],
        ),
        (
            "speaks before the socket is open",
            false,
            vec![socket(1), says(1, piece())],
        ),
        (
            "reads what no socket said",
            false,
            vec![socket(1), says(1, Says::Read { bytes: 1 })],
        ),
        (
            "drops a socket twice",
            true,
            vec![socket(1), says(1, Says::Drops), says(1, Says::Drops)],
        ),
        (
            "says that another brought it",
            false,
            vec![asks(with(ask(1, &own("behind")), |message| {
                if let ToHost::Ask { by, .. } = message {
                    *by = Some(Request(5));
                }
            }))],
        ),
        (
            "goes on behind a lie",
            false,
            vec![
                asks(with(ask(1, &own("a")), |message| {
                    if let ToHost::Ask { method, .. } = message {
                        *method = Str::new("CONNECT").expect("short");
                    }
                })),
                asks(ask(2, &own("behind"))),
                cancel(2),
            ],
        ),
        (
            "asks for what no server has",
            false,
            vec![asks(ask(1, "ftp://a.test/")), asks(ask(2, &own("behind")))],
        ),
        (
            "guards a request with words that say nothing",
            true,
            guarded(ask(1, &own("a")), 2, &["", "\u{e9} 'nonce- ://:x"])
                .into_iter()
                .chain([Hears(1)])
                .collect(),
        ),
        (
            "has more guards than there may be",
            false,
            guarded(ask(1, &own("behind")), 65, &[]),
        ),
        (
            "has more guards than it said",
            false,
            guarded(ask(1, &own("a")), 1, &["*", "*"]),
        ),
        (
            "has more words in its guards than there may be",
            false,
            guarded(ask(1, &own("behind")), 1, &[&"* ".repeat(5000)]),
        ),
        (
            "asks a host with an escape in its name",
            true,
            vec![asks(ask(1, "http://a*b.test/")), Hears(1)],
        ),
    ];
    let put = |of: &mut Shape<'_>| *of.method = Str::new("PUT").expect("short");
    let post = |of: &mut Shape<'_>| *of.method = Str::new("POST").expect("short");
    let json = [("Content-Type", "application/json")];
    let by_script = |of: &mut Shape<'_>| *of.destination = Destination::None;
    let far = |path: &str| own(path).replace("localhost", "far.test");
    let of_visits = of_visits.into_iter().chain([
        (
            "deletes elsewhere without CORS",
            false,
            crosses(&own(""), &[], |of| {
                by_script(of);
                *of.method = Str::new("DELETE").expect("short");
            }),
        ),
        (
            "posts JSON elsewhere without CORS",
            false,
            crosses(&own(""), &json, |of| {
                by_script(of);
                post(of);
            }),
        ),
        (
            "sends a header elsewhere without CORS",
            false,
            crosses(&own(""), &[("X-A", "1")], by_script),
        ),
        (
            "says more than there may be of a safe header without CORS",
            false,
            crosses(
                &own(""),
                &[("Accept", &"a".repeat(100)), ("Accept", &"a".repeat(100))],
                by_script,
            ),
        ),
        (
            "puts an image elsewhere",
            false,
            crosses(&own(""), &[], |of| {
                *of.mode = Mode::Cors;
                put(of);
            }),
        ),
        (
            "has a header on an image",
            false,
            crosses(&own(""), &[("X-A", "1")], |of| *of.mode = Mode::Cors),
        ),
        (
            "has a module without CORS",
            false,
            crosses(&own(""), &[], |of| *of.destination = Destination::Json),
        ),
        (
            "asks what is kept of another origin",
            false,
            crosses(&own(""), &[], |of| {
                by_script(of);
                *of.cache = Cache::OnlyIfCached;
            }),
        ),
        (
            "posts ahead",
            false,
            crosses(&own(""), &[], |of| {
                by_script(of);
                post(of);
                *of.is_prefetch = true;
            }),
        ),
        (
            "says the address space of a picture",
            false,
            crosses(&own(""), &[], |of| *of.target = Some(AddressSpace::Local)),
        ),
        (
            "leaves for elsewhere by a method that no form has",
            false,
            leaves(&own(""), "DELETE", &[]),
        ),
        (
            "leaves for elsewhere with a header that no form has",
            false,
            leaves(&own(""), "POST", &json),
        ),
        ("says that a sheet asked with a method", false, {
            let sheet = with(ask(1, &own("a")), |message| {
                if let ToHost::Ask { destination, .. } = message {
                    *destination = Destination::Style;
                }
            });
            let asked = with(ask(2, &own("behind")), |message| {
                if let ToHost::Ask {
                    destination, by, ..
                } = message
                {
                    (*destination, *by) = (Destination::None, Some(Request(1)));
                }
            });
            vec![asks(sheet), Hears(1), asks(asked)]
        }),
        (
            "has a frame go by a method that no form has",
            false,
            vec![
                enters(),
                asks(with(for_frame(ask(1, &own("behind"))), |message| {
                    if let ToHost::Ask { method, .. } = message {
                        *method = Str::new("DELETE").expect("short");
                    }
                })),
            ],
        ),
        (
            "has a cookie of a document that a window without a frame would show",
            false,
            vec![
                asks(for_frame(ask(1, &far("bank")))),
                Hears(1),
                by_next(sets_cookie()),
            ],
        ),
        (
            "asks as a document that a window without a frame would show",
            false,
            vec![
                asks(for_frame(ask(1, &far("bank")))),
                Hears(1),
                by_next(ask(2, &own("behind"))),
            ],
        ),
        (
            "has a frame go to an address that is none",
            false,
            vec![
                asks(for_frame(ask(1, "x"))),
                Hears(1),
                by_next(sets_cookie()),
            ],
        ),
        (
            "has a cookie of a document of another site that its server does not send",
            false,
            vec![
                enters(),
                asks(for_frame(ask(1, &far("nothing")))),
                Hears(1),
                by_next(sets_cookie()),
            ],
        ),
        (
            "has frames whose servers send no document",
            true,
            vec![
                enters(),
                asks(for_frame(ask(1, &own("nothing")))),
                Hears(1),
                asks(for_frame(ask(2, &far("nothing")))),
                Hears(2),
            ],
        ),
        (
            "asks the zone for what nobody knows",
            false,
            stays(1, &[99, 1], false),
        ),
        (
            "asks for its caches in words that nobody knows",
            false,
            stays(1, &[1, 99, 1], false),
        ),
        (
            "has a cache keep what is not there",
            true,
            keeps_what_is_not_there(),
        ),
        (
            "connects to workers that it may not have",
            true,
            connects_what_it_may_not(&own("shared"), &far("shared")),
        ),
        (
            "has service workers do what they may not",
            true,
            serves(&own("a"), &far("behind")),
        ),
        (
            "speaks as a service worker, and to some that are not there",
            true,
            speaks_as_a_service(),
        ),
        (
            "asks for its service workers in words that nobody knows",
            false,
            stays(1, &[2, 99, 1], false),
        ),
        (
            "does what it may not to databases",
            true,
            does_to_databases(),
        ),
        ("asks for locks as it may not", true, asks_for_locks()),
        (
            "asks for its databases in words that nobody knows",
            false,
            stays(1, &[3, 99, 1], false),
        ),
        (
            "reports what is no report",
            false,
            crosses(&own(""), &json, |of| {
                *of.destination = Destination::Report;
                post(of);
            }),
        ),
    ]);
    let of_visits = of_visits.into_iter().chain([(
        "rests for the memory of paths that a visit has none of",
        false,
        vec![asks(ToHost::Resting {
            document: PAGE,
            waits: Waits::Memory,
            at: 0,
            inputs: 0,
            is_awaited: false,
            memory: 0,
            done: 0,
            again: 0,
            heard: 0,
            woken: 0,
        })],
    )]);
    let of_solvers = [
        (
            "is gone while a request of it waits for the visit's",
            vec![asks(ask(1, &own("unasked"))), Ends],
        ),
        (
            "has a service worker of its own",
            serves(&own("behind"), &far("behind")),
        ),
        ("wakes a service worker", speaks_as_a_service()),
        ("does something to databases", does_to_databases()),
        ("asks for locks", asks_for_locks()),
        (
            "says that a path rests on a document that it heard nothing of",
            rests_on_another(),
        ),
        (
            "loads a script by a POST",
            crosses(&own(""), &json, |of| {
                *of.destination = Destination::Script;
                post(of);
            }),
        ),
        (
            "asks without a method, and goes on for longer than the zone reads at once",
            asks_and_says(&own("behind")),
        ),
    ];
    let of_visits = of_visits.into_iter().map(|(what, goes_on, acts)| Lie {
        what,
        goes_on,
        is_solvers: false,
        acts,
    });
    let of_solvers = of_solvers.into_iter().map(|(what, acts)| Lie {
        what,
        goes_on: true,
        is_solvers: true,
        acts,
    });
    of_visits.chain(of_solvers).collect()
}

/// What a path says to another document, behind what it says that a third one told it.
fn rests_on_another() -> Vec<Act> {
    let none = Event {
        place: 0,
        digest: None,
    };
    let of = Proposed {
        own: Navigable(0),
        other: Navigable(1),
        origin: Str::new("*").expect("short"),
        value: Bytes::new(Vec::new()).expect("short"),
        is: Event {
            place: 1,
            digest: Some(1),
        },
        before: none,
        heard: none,
        is_forced: false,
        with: List::new(vec![Str::new("https://bank.test").expect("short")]).expect("one"),
    };
    let bytes = Long::Proposes { of }.bytes().expect("it has room");
    vec![asks(ToHost::Part {
        document: PAGE,
        bytes: Bytes::new(bytes).expect("short"),
        last: true,
    })]
}

/// A request that no page makes, and behind it many questions, each of which names the one before it.
fn asks_and_says(address: &str) -> Vec<Act> {
    let wrong = with(ask(1, address), |message| {
        if let ToHost::Ask { method, .. } = message {
            *method = Str::new("").expect("short");
        }
    });
    let questions = (0..50_000).map(|number| {
        let question = Question {
            number,
            before: number.checked_sub(1),
            sources: none(),
            of: none(),
            what: What::Json,
            yes: true,
            given: false,
        };
        let bytes = Long::Question { question }.bytes().expect("it has room");
        ToHost::Part {
            document: PAGE,
            bytes: Bytes::new(bytes).expect("short"),
            last: true,
        }
    });
    [wrong].into_iter().chain(questions).map(asks).collect()
}

/// The renderer's side.
fn renderer() -> ! {
    let mut locked = lockdown(Role::Renderer, &[]);
    let mut channel = locked.channel();
    let _sealed = locked.seal();
    let mut reader = Reader::default();
    let mut opens = Vec::new();
    let mut is_visits = false;
    while !next(&mut channel, &mut reader, |message| match message {
        ToRenderer::Commit { paths, .. } => {
            is_visits = *paths == Paths::Visit;
            false
        }
        ToRenderer::Opens { bytes, last, .. } => {
            opens.extend_from_slice(bytes);
            *last
        }
        _ => false,
    }) {}
    let opens = Opens::of(&opens).expect("the zone says how the page opens");
    let address = opens.address.to_string();
    let to = CIRCLES.iter().find(|(from, _)| address.ends_with(from));
    let to = to.map(|(_, to)| (*to).to_owned()).or_else(|| {
        let (_, number) = address.split_once("/on")?;
        Some(format!("/on{}", number.parse::<u32>().ok()? + 1))
    });
    if let Some((_, asked)) = OWN.iter().find(|(own, _)| address == *own) {
        asks_by_itself(&mut channel, reader, &address, asked);
    }
    if let Some(own) = address.strip_suffix("/keeps") {
        keeps_a_key(&mut channel, reader, own);
    }
    if let Some(own) = address.strip_suffix("/reads") {
        reads_the_clipboard(&mut channel, reader, own);
    }
    if let Some(own) = address.strip_suffix("/left") {
        speaks_as_a_left_one(&mut channel, reader, own);
    }
    if let Some(own) = address.strip_suffix("/stranger") {
        asks_for_another(&mut channel, reader, own);
    }
    if let Some(own) = address.strip_suffix("/hears") {
        hears_large(&mut channel, reader, own);
    }
    if address.ends_with("/large") {
        posts_large(&mut channel, reader);
    }
    if let Some((own, count)) = address.split_once("/posts") {
        shows_a_poster(&mut channel, reader, own, count);
    }
    if let Some((own, count)) = address.split_once("/poster") {
        let count = count.parse().expect("how many it posts");
        posts_much(&mut channel, reader, own, count);
    }
    if let Some((own, place)) = address.split_once("/pictures") {
        let place = place.parse().expect("the place of a lie");
        shows_pictures(&mut channel, reader, own, place);
    }
    if let Some(own) = address.strip_suffix("/presses") {
        passes_presses(&mut channel, reader, own, true);
    }
    if let Some(own) = address.strip_suffix("/forges") {
        passes_presses(&mut channel, reader, own, false);
    }
    if let Some((own, what)) = address.split_once("/left-by/") {
        does_as_it_is_left(&mut channel, reader, own, what);
    }
    if let Some(own) = address.strip_suffix("/offers") {
        offers_a_menu(&mut channel, reader, own);
    }
    if let Some(own) = address.strip_suffix("/fills") {
        fills_the_jar(&mut channel, reader, own);
    }
    if let Some(own) = address.strip_suffix("/scripts") {
        loads_scripts(&mut channel, reader, own, is_visits);
    }
    if let Some(own) = address.strip_suffix("/spells") {
        spells_its_address(&mut channel, reader, own);
    }
    if let Some(to) = to {
        goes_round(&mut channel, reader, &address, &to, is_visits);
    }
    let (own, place) = address
        .split_once("/?")
        .expect("the page's address has a query");
    let place: usize = place.parse().expect("the place of a lie");
    let lie = lies(own).swap_remove(place);
    let acts = match lie.is_solvers == is_visits {
        // The one that tells no lie: the visit asks for something once the other is gone, at a later moment of the page.
        true => vec![asks(ask(1, &format!("{own}/later"))), Hears(1)],
        false => lie.acts,
    };
    let mut last = 0;
    let mut said = Vec::new();
    for act in acts {
        match act {
            Asks(message) => {
                if let ToHost::Ask { request, .. } = &*message {
                    last = request.0;
                }
                said.extend(frame(&*message));
            }
            Ends => {
                channel.write_all(&said).expect("the zone hears");
                std::process::exit(0);
            }
            Hears(request) => {
                channel.write_all(&said).expect("the zone hears");
                said.clear();
                while !next(&mut channel, &mut reader, |message| match message {
                    ToRenderer::Ended { request: of, .. } => of.0 == request,
                    ToRenderer::Stream {
                        request: of, comes, ..
                    } => {
                        use apiclient_messages::streams::Comes;
                        match comes {
                            Comes::Bytes { .. } => request == 0,
                            Comes::Ends { .. } => of.0 == request,
                            Comes::Head => false,
                        }
                    }
                    _ => false,
                }) {}
            }
        }
    }
    let after = with(ask(last + 1, &format!("{own}/after")), |message| {
        if let ToHost::Ask { at, .. } = message {
            *at = 100;
        }
    });
    said.extend(frame(&after));
    // Where it lied, the zone may be gone by now.
    let _ = channel.write_all(&said);
    loop {
        next(&mut channel, &mut reader, |_| false);
    }
}

/// Reads until this is so of a message, or until what came is all read.
fn next(
    channel: &mut Channel,
    reader: &mut Reader<ToRenderer>,
    mut is_it: impl FnMut(&ToRenderer) -> bool,
) -> bool {
    while let Some(message) = reader.take().expect("the zone sends messages") {
        if is_it(&message) {
            return true;
        }
    }
    let mut bytes = [0; 4096];
    let count = channel.read(&mut bytes).unwrap_or(0);
    if count == 0 {
        std::process::exit(0);
    }
    reader.push(&bytes[..count]);
    false
}

/// The answer to each request.
fn answer(asked: &Asked) -> Sends {
    if asked.path == "/later" {
        std::thread::sleep(Duration::from_millis(200));
    }
    if asked.path == "/nothing" {
        return Sends {
            bytes: "HTTP/1.1 204 No Content\r\n\r\n".into(),
            closes: false,
        };
    }
    let length = if asked.path == "/slow" { 9 } else { 3 };
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: ";
    Sends {
        bytes: format!("{head}{length}\r\n\r\nabc").into(),
        closes: false,
    }
}

/// Runs a host at the page of a lie. Why it is not as it should be.
fn run(programs: &Programs, place: usize, lie: &Lie) -> Result<(), String> {
    let server: Server = Arc::new(answer);
    let has = Has {
        solver: lie.is_solvers,
        ..Has::default()
    };
    let path = format!("/?{place}");
    let mut host = Host::start(programs, &place.to_string(), server, &path, has);
    loop {
        match host.next(Duration::from_secs(60)) {
            None => return Err(host.states("nothing came of it".to_owned())),
            Some(Seen::Asked(path)) if path == "/behind" => {
                return Err("what stands behind the lie was asked for".to_owned());
            }
            Some(Seen::Asked(path)) if path == "/after" => {
                if !lie.goes_on {
                    return Err("the renderer goes on".to_owned());
                }
                // It has a moment for what the lie still does to it.
                while let Some(seen) = host.next(Duration::from_millis(200)) {
                    if let Seen::Ended(status) = seen {
                        return host.is_well(status);
                    }
                }
                return host.stop();
            }
            Some(Seen::Said(line)) if line.contains("@PAGEGONE") && lie.goes_on => {
                return Err(line);
            }
            Some(Seen::Ended(status)) => {
                return match lie.goes_on {
                    true => Err(host.states(format!("the host ended with {status}"))),
                    false => host.is_well(status),
                };
            }
            Some(_) => {}
        }
    }
}

/// What comes between a press of Ctrl and V in a page and the page's word that it has no use for the key, and whether the person's text comes to
/// it for that.
const KEYS: [(&str, bool); 4] = [
    ("nothing", true),
    ("another text on the clipboard", false),
    ("another tab", false),
    ("more time than an act has", false),
];

/// It holds the key back until the window has another size, or until the person is back from another tab.
fn keeps_a_key(channel: &mut Channel, mut reader: Reader<ToRenderer>, own: &str) -> ! {
    let (mut request, mut kept, mut was_hidden) = (0, None, false);
    let mut asks = |channel: &mut Channel, path: &str| {
        request += 1;
        let asked = ask(request, &format!("{own}/{path}"));
        channel.write_all(&frame(&asked)).expect("the zone hears");
    };
    loop {
        let mut says = None;
        let mut leaves = None;
        next(channel, &mut reader, |message| {
            match message {
                ToRenderer::Input { input, .. } => match input {
                    Input::Key { key } if key.is_down && &*key.key == "x" => says = Some("hears"),
                    Input::Key { key } if key.is_down && &*key.key == "v" => {
                        kept = Some(key.act);
                        says = Some("given");
                    }
                    Input::Window { window } => {
                        let is_back = was_hidden && !window.is_hidden;
                        if is_back || kept.is_some() && window.page.width == 900 {
                            leaves = kept.take();
                        }
                        was_hidden = window.is_hidden;
                    }
                    _ => {}
                },
                ToRenderer::Pasted { .. } => says = Some("pasted"),
                _ => {}
            }
            true
        });
        if let Some(act) = leaves {
            let did = Did::LeavesKey { act };
            did_so(channel, did);
            says = Some("left");
        }
        if let Some(path) = says {
            asks(channel, path);
        }
    }
}

/// It asks for what is on the clipboard three times at once, and says what comes of each.
fn reads_the_clipboard(channel: &mut Channel, mut reader: Reader<ToRenderer>, own: &str) -> ! {
    let mut request = 0;
    let mut is_begun = false;
    loop {
        let mut says = Vec::new();
        let mut begins = false;
        next(channel, &mut reader, |message| {
            match message {
                ToRenderer::Input {
                    input: Input::Key { key },
                    ..
                } if key.is_down && &*key.key == "x" => begins = !is_begun,
                ToRenderer::Input {
                    input: Input::ReadsNothing { number },
                    ..
                } => says.push(format!("nothing-{number}")),
                ToRenderer::Pasted { read, .. } => says.push(format!("brings-{read:?}")),
                _ => {}
            }
            true
        });
        if begins {
            is_begun = true;
            for number in 1..=3 {
                did_so(channel, Did::ReadsClipboard { number });
            }
        }
        for path in says {
            request += 1;
            let asked = ask(request, &format!("{own}/{path}"));
            channel.write_all(&frame(&asked)).expect("the zone hears");
        }
    }
}

/// Its frame shows a document and then another one, and it goes on to speak as the first: once before the second spoke, as a page does that hears
/// that it goes, and once behind that.
fn speaks_as_a_left_one(channel: &mut Channel, mut reader: Reader<ToRenderer>, own: &str) -> ! {
    let entered = hosts::enters(PAGE, Navigable(1));
    channel.write_all(&frame(&entered)).expect("the zone hears");
    let mut shows = |channel: &mut Channel, request: u32, path: &str| {
        let asked = for_frame(ask(request, &format!("{own}/{path}")));
        channel.write_all(&frame(&asked)).expect("the zone hears");
        let (mut shown, mut is_there) = (None, false);
        while !is_there {
            next(channel, &mut reader, |message| {
                match message {
                    ToRenderer::FrameIs { document, .. } => shown = Some(*document),
                    ToRenderer::Ended { .. } => is_there = true,
                    _ => {}
                }
                is_there
            });
        }
        shown.expect("a server has it")
    };
    let first = shows(channel, 1, "a");
    let second = shows(channel, 2, "a");
    let mut said = Vec::new();
    let all = [
        (first, "last"),
        (second, "next"),
        (first, "late"),
        (PAGE, "after"),
    ];
    for (request, (by, what)) in (3..).zip(all) {
        let cookie = Str::new(format!("{what}=1")).expect("short");
        let did = Long::Did {
            at: 0,
            did: Did::Cookie { cookie },
        };
        said.extend(frame(&ToHost::Part {
            document: by,
            bytes: Bytes::new(did.bytes().expect("short")).expect("short"),
            last: true,
        }));
        let asked = with(ask(request, &format!("{own}/{what}")), |message| {
            if let ToHost::Ask {
                document,
                credentials,
                at,
                ..
            } = message
            {
                (*document, *credentials, *at) = (by, Credentials::Include, request * 50);
            }
        });
        said.extend(frame(&asked));
    }
    // What it posts then is for nobody, and is no part of what the page may post.
    let value = Bytes::new(vec![0; 30_000]).expect("short");
    let to = To::Window {
        from: Navigable::OWN,
        to: Navigable(9),
        target: Str::new("*").expect("short"),
    };
    let mut left = 30 * Post::weight(30_000, 0);
    for _ in 0..30 {
        let post = Post {
            to: to.clone(),
            ports: none(),
            value: value.clone(),
            came: 0,
        };
        let mut part = did_of(Did::Posts { post });
        if let ToHost::Part { document, .. } = &mut part {
            *document = first;
        }
        said.extend(frame(&part));
    }
    channel.write_all(&said).expect("the zone hears");
    while left > 0 {
        next(channel, &mut reader, |message| {
            if let ToRenderer::Input {
                input: Input::PostsTaken { weight },
                ..
            } = message
            {
                left -= weight;
            }
            left == 0
        });
    }
    // Then the frame shows a document that nothing was asked for, and the second one is gone too, half a second later.
    let blank = Change::Local {
        window: Navigable(1),
    };
    did_so(channel, Did::Windows { change: blank });
    let all = [
        (PAGE, "owed", 400),
        (second, "blank", 1200),
        (PAGE, "end", 1300),
    ];
    for (request, (by, what, moment)) in (7..).zip(all) {
        let asked = with(ask(request, &format!("{own}/{what}")), |message| {
            if let ToHost::Ask { document, at, .. } = message {
                (*document, *at) = (by, moment);
            }
        });
        let begun = Instant::now();
        while begun.elapsed() < Duration::from_millis(600) {
            std::hint::spin_loop();
        }
        channel.write_all(&frame(&asked)).expect("the zone hears");
    }
    loop {
        next(channel, &mut reader, |_| false);
    }
}

/// Its frame has a document of another site.
fn shows_far(channel: &mut Channel, reader: &mut Reader<ToRenderer>, address: &str) {
    shows_at(channel, reader, 1, address);
}

/// The same of its frame of this number, of which it has those before it.
fn shows_at(channel: &mut Channel, reader: &mut Reader<ToRenderer>, number: u32, address: &str) {
    let entered = hosts::enters(PAGE, Navigable(number));
    channel.write_all(&frame(&entered)).expect("the zone hears");
    let asked = with(for_frame(ask(number, address)), |message| {
        if let ToHost::Ask {
            frame: Some(of), ..
        } = message
        {
            of.window = Navigable(number);
        }
    });
    channel.write_all(&frame(&asked)).expect("the zone hears");
    while !next(
        channel,
        reader,
        |message| matches!(message, ToRenderer::Ended { request, .. } if request.0 == number),
    ) {}
    let sized = ToHost::FrameSized {
        document: PAGE,
        request: Request(number),
        size: Size {
            width: 100,
            height: 100,
        },
        zoom: Zoom::ONE,
        owner: Owner::NONE,
    };
    channel.write_all(&frame(&sized)).expect("the zone hears");
}

/// It asks for something of another site in each way that a renderer has, a navigation with either word on whether the person followed a link, and
/// then for its own.
fn asks_for_another(channel: &mut Channel, mut reader: Reader<ToRenderer>, own: &str) -> ! {
    let far = format!("{}/behind", own.replace("localhost", "far.test"));
    let mut said = vec![
        ask(1, &far),
        for_script(ask(2, &far)),
        hosts::enters(PAGE, Navigable(1)),
        for_frame(ask(3, &far)),
        did_of(posts_to(Navigable::OTHERS, 1)),
    ];
    for is_of_link in [true, false] {
        let to = Target {
            is_of_link,
            ..to(&far)
        };
        said.push(did_of(Did::Leaves { to }));
    }
    said.push(ask(4, &format!("{own}/after")));
    let said: Vec<u8> = said.iter().flat_map(frame).collect();
    channel.write_all(&said).expect("the zone hears");
    loop {
        next(channel, &mut reader, |_| false);
    }
}

/// How many frames post a message as long as one may be to the page around them.
const LARGE: u32 = 20;

/// It reads nothing for a while, as a page that computes, and has all of the messages then.
fn hears_large(channel: &mut Channel, mut reader: Reader<ToRenderer>, own: &str) -> ! {
    for number in 1..=LARGE {
        let far = own.replace("localhost", &format!("a{number}.test"));
        shows_at(channel, &mut reader, number, &format!("{far}/large"));
    }
    for number in 1..=LARGE {
        did_so(channel, posts_to(number, 1));
    }
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_secs(8) {
        std::hint::spin_loop();
    }
    let mut heard = 0;
    while heard < LARGE {
        next(channel, &mut reader, |message| {
            heard += u32::from(matches!(message, ToRenderer::Posted { last: true, .. }));
            heard == LARGE
        });
    }
    let after = ask(LARGE + 1, &format!("{own}/after"));
    channel.write_all(&frame(&after)).expect("the zone hears");
    loop {
        next(channel, &mut reader, |_| false);
    }
}

/// A message of so many bytes for the window of this number.
fn posts_to(window: u32, bytes: usize) -> Did {
    let post = Post {
        to: To::Window {
            from: Navigable::OWN,
            to: Navigable(window),
            target: Str::new("*").expect("short"),
        },
        ports: none(),
        value: Bytes::new(vec![0; bytes]).expect("as long as one may be"),
        came: 0,
    };
    Did::Posts { post }
}

/// It posts once the page around it has said something.
fn posts_large(channel: &mut Channel, mut reader: Reader<ToRenderer>) -> ! {
    let is_said = |message: &ToRenderer| matches!(message, ToRenderer::Posted { .. });
    while !next(channel, &mut reader, is_said) {}
    let did = posts_to(Navigable::OTHERS, 16_000_000);
    let bytes = Long::Did { at: 0, did }.bytes().expect("it has room");
    let mut pieces = bytes.chunks(ToRenderer::BODY).peekable();
    while let Some(piece) = pieces.next() {
        let part = ToHost::Part {
            document: PAGE,
            bytes: Bytes::new(piece).expect("a piece"),
            last: pieces.peek().is_none(),
        };
        channel.write_all(&frame(&part)).expect("the zone hears");
    }
    loop {
        next(channel, &mut reader, |_| false);
    }
}

/// It has a port of its frame's, which it never starts.
fn shows_a_poster(
    channel: &mut Channel,
    mut reader: Reader<ToRenderer>,
    own: &str,
    count: &str,
) -> ! {
    let far = own.replace("localhost", "far.test");
    shows_far(channel, &mut reader, &format!("{far}/poster{count}"));
    loop {
        next(channel, &mut reader, |_| false);
    }
}

/// It posts so many messages to that port, whatever the zone says of the room for them.
fn posts_much(channel: &mut Channel, mut reader: Reader<ToRenderer>, own: &str, count: usize) -> ! {
    let port = Port(1);
    let empty = || Bytes::new(vec![0; 30_000]).expect("short");
    let goes = Goes {
        port,
        is_new: true,
        heard: 0,
    };
    let to = To::Window {
        from: Navigable::OWN,
        // The page around it has the first number that the zone gives.
        to: Navigable(Navigable::OTHERS),
        target: Str::new("*").expect("short"),
    };
    let ports = List::new(vec![goes]).expect("short");
    did_so(
        channel,
        Did::Posts {
            post: Post {
                to,
                ports,
                value: empty(),
                came: 0,
            },
        },
    );
    let post = Post {
        to: To::Port { port },
        ports: none(),
        value: empty(),
        came: 0,
    };
    let post = frame(&did_of(Did::Posts { post }));
    // Where it said too much, the zone may be gone by now.
    (0..count).for_each(|_| _ = channel.write_all(&post));
    let _ = channel.write_all(&frame(&ask(1, &format!("{own}/after"))));
    loop {
        next(channel, &mut reader, |_| false);
    }
}

/// A page that others post much to is not ended for that.
fn a_receiver_has_what_others_say(programs: &Programs) -> Result<(), String> {
    let mut host = Host::start(
        programs,
        "hears",
        Arc::new(answer),
        "/hears",
        Has::default(),
    );
    let found = waits_for(&mut host, "/after", Duration::from_secs(60))?;
    host.stop()?;
    found
        .then_some(())
        .ok_or_else(|| host.states("it is gone, or lacks some".to_owned()))
}

/// Nothing of a site that the person isolated is asked for by a renderer of another one, whatever that says. Without the isolation it is.
fn nobody_reaches_an_isolated_site(programs: &Programs, is_isolated: bool) -> Result<(), String> {
    let name = format!("isolated-{is_isolated}");
    if is_isolated {
        let profile = programs.profile(&name).join("Default");
        std::fs::create_dir_all(&profile).expect("a profile of its own");
        let text = "apiclient-isolated-sites/1\nhttp://far.test\n";
        std::fs::write(profile.join("Isolated Sites"), text).expect("it is our own");
    }
    let mut host = Host::start(
        programs,
        &name,
        Arc::new(answer),
        "/stranger",
        Has::default(),
    );
    let rest = Duration::from_secs(60);
    let found = match is_isolated {
        true => waits_for(&mut host, "/after", rest)?,
        false => waits_for(&mut host, "/behind", rest)?,
    };
    let is_reached = waits_for(&mut host, "/behind", Duration::from_millis(500))?;
    host.stop()?;
    (found && is_reached != is_isolated)
        .then_some(())
        .ok_or_else(|| host.states(format!("the site is reached: {is_reached}")))
}

/// The zone keeps so much of what one renderer posts for others and no more.
fn posts_end_somewhere(programs: &Programs, count: usize, goes_on: bool) -> Result<(), String> {
    let path = format!("/posts{count}");
    let mut host = Host::start(
        programs,
        &path[1..],
        Arc::new(answer),
        &path,
        Has::default(),
    );
    let found = waits_for(
        &mut host,
        "/after",
        Duration::from_secs(if goes_on { 30 } else { 5 }),
    )?;
    host.stop()?;
    (found == goes_on)
        .then_some(())
        .ok_or_else(|| host.states(format!("the poster goes on: {found}")))
}

/// Pictures of which the window finds what they name, or that end their renderer, and whether it goes on behind them.
const PICTURES: [(&str, bool); 3] = [
    ("numbers as large as they go", true),
    ("a filter of a layer that there is not", false),
    ("a frame in a layer that there is not", false),
];

/// The picture of this number that the lie at this place among `PICTURES` has.
fn lying_picture(place: usize, number: u32) -> ToHost {
    fn all<T: Clone, const N: usize>(of: T) -> List<T, N> {
        List::new(vec![of; N]).expect("as many as there may be")
    }
    let far = Area {
        left: 0,
        top: 0,
        right: u32::MAX,
        bottom: u32::MAX,
    };
    let most = Number(f32::MAX);
    let mut said = drawn(number);
    let ToHost::Drawn { frame, .. } = &mut said else {
        unreachable!("it was just made");
    };
    let backdrop = |layer: u32| Backdrop {
        layer,
        area: far.clone(),
        map: [most; 6],
        steps: all(Step::Blur { sigma: most }),
    };
    // By turns a window and a film that are not there.
    let of = match number % 3 {
        0 => Whose::Film { film: Film(9) },
        _ => Whose::Window {
            window: Navigable(1),
        },
    };
    let embed = |layer: u32, at: Number| Embed {
        layer,
        of,
        map: [Number(1.0), at, at, most, at, at],
        width: u32::MAX,
        height: u32::MAX,
        cut: far.clone(),
        is_masked: true,
    };
    let layer = |on: Ground| Layer { on, opacity: most };
    match place {
        0 => {
            let most_of = if number % 2 == 0 { u32::MAX } else { 1 << 31 };
            (frame.width, frame.height) = (most_of, most_of);
            (frame.left, frame.top, frame.wheels) = (most_of, most_of, u32::MAX);
            (frame.across, frame.down) = (number * 300, number * 300);
            let scrollers = (0..16).map(|at| Scroller {
                number: at,
                on: match at {
                    0 => Ground::Page,
                    _ if at % 2 == 0 => Ground::Scroller { at: at - 1 },
                    _ => Ground::Sticky { at: at - 1 },
                },
                port: far.clone(),
                cut: Cut {
                    area: far.clone(),
                    corners: [most; 4],
                },
                width: u32::MAX,
                height: u32::MAX,
                left: most_of,
                top: most_of,
            });
            frame.scrollers = List::new(scrollers.collect()).expect("as many as there may be");
            let held = || Held {
                end: Some([most, Number(f32::MIN)]),
                start: Some([Number(f32::MIN), most]),
            };
            let stickies = (0..16).map(|at| Sticky {
                on: Ground::Scroller { at },
                across: held(),
                down: held(),
            });
            frame.stickies = List::new(stickies.collect()).expect("as many as there may be");
            let layers = (0..32).map(|at| match at % 3 {
                0 => layer(Ground::Sticky { at: at % 16 }),
                _ => layer(Ground::Scroller { at: at % 16 }),
            });
            let layers = layers.chain([layer(Ground::Page), layer(Ground::Window)]);
            frame.layers = List::new(layers.skip(2).collect()).expect("as many as there may be");
            let tiles = (0..320).map(|place| Tile {
                place,
                column: if place % 3 == 0 { u32::MAX } else { place },
                row: if place % 5 == 0 { most_of / 256 } else { 0 },
                layer: place % 32,
            });
            frame.tiles = List::new(tiles.collect()).expect("as many as there may be");
            frame.backdrops = all(backdrop(number % 32));
            frame.map = Some([most; 6]);
            let groups = (0..32).map(|first| Group {
                first,
                end: first + 1,
                opacity: most,
            });
            frame.groups = List::new(groups.collect()).expect("as many as there may be");
            frame.embeds = all(embed(
                31,
                if number % 2 == 0 {
                    most
                } else {
                    Number(f32::MIN)
                },
            ));
            frame.holds = all(far);
        }
        1 => {
            frame.layers = List::new(vec![layer(Ground::Page)]).expect("short");
            frame.backdrops = List::new(vec![backdrop(1)]).expect("short");
        }
        _ => {
            frame.layers = List::new(vec![layer(Ground::Page)]).expect("short");
            frame.embeds = List::new(vec![embed(1, Number(0.0))]).expect("short");
        }
    }
    said
}

/// The page has one picture after the other, each once the window showed the one before it.
fn shows_pictures(
    channel: &mut Channel,
    mut reader: Reader<ToRenderer>,
    own: &str,
    place: usize,
) -> ! {
    for number in 1..=4 {
        // Where it lied, the zone may be gone by now.
        let _ = channel.write_all(&frame(&lying_picture(place, number)));
        let is_it = |message: &ToRenderer| matches!(message, ToRenderer::Shown { frame, .. } if *frame == number);
        while !next(channel, &mut reader, is_it) {}
    }
    let _ = channel.write_all(&frame(&ask(1, &format!("{own}/after"))));
    loop {
        next(channel, &mut reader, |_| false);
    }
}

/// The window has what a renderer drew, whatever the picture says of itself.
fn a_picture_ends_no_window(
    programs: &Programs,
    place: usize,
    goes_on: bool,
) -> Result<(), String> {
    let has = Has {
        by_hand: true,
        ..Has::default()
    };
    let path = format!("/pictures{place}");
    let mut host = Host::start(programs, &path[1..], Arc::new(answer), &path, has);
    host.person("resize 1200 800\nmove 200 300\nwheel 0 100\n");
    loop {
        match host.next(Duration::from_secs(30)) {
            Some(Seen::Asked(path)) if path == "/after" => {
                return match goes_on {
                    true => host.stop(),
                    false => Err("the renderer goes on".to_owned()),
                };
            }
            Some(Seen::Said(line)) if line.contains("@PAGEGONE") => {
                return match goes_on {
                    true => Err(line),
                    false => host.stop(),
                };
            }
            Some(Seen::Ended(status)) => {
                return Err(host.states(format!("the host ended with {status}")));
            }
            None => return Err(host.states("nothing came of it".to_owned())),
            Some(_) => {}
        }
    }
}

/// The page of a tab passes each press on to its frame, whose document is of another site, and that passes it to every window that it knows by a
/// number. Each asks for something by the first press that it hears of, and the page for something else by the same one again.
fn passes_presses(
    channel: &mut Channel,
    mut reader: Reader<ToRenderer>,
    own: &str,
    is_tabs: bool,
) -> ! {
    use apiclient_messages::visit::{Act as OfPointer, Place};
    let far = own.replace("localhost", "far.test");
    let (mut request, mut heard) = (0, Vec::new());
    if is_tabs {
        // The pointer is over a page that stands in the window.
        channel
            .write_all(&frame(&drawn(1)))
            .expect("the zone hears");
        shows_far(channel, &mut reader, &format!("{far}/forges"));
        request += 1;
    }
    loop {
        let mut press = None;
        let mut is_moved = false;
        next(channel, &mut reader, |message| {
            match message {
                // The wheel stands still, and Tab goes on from no frame to the document around it itself.
                ToRenderer::Input {
                    input:
                        Input::Turns { .. }
                        | Input::Tabs {
                            window: Navigable::OWN,
                            ..
                        },
                    ..
                } => is_moved = is_tabs,
                ToRenderer::Input {
                    input: Input::Pointer { pointer },
                    ..
                } if matches!(pointer.act, OfPointer::Press { .. }) => {
                    press = Some(pointer.number);
                }
                _ => {}
            }
            is_moved || press.is_some()
        });
        if is_moved {
            request += 1;
            let asked = ask(request, &format!("{own}/forged"));
            channel.write_all(&frame(&asked)).expect("the zone hears");
        }
        let Some(act) = press else {
            continue;
        };
        let to: Vec<u32> = match is_tabs {
            true => vec![1],
            false => (0..8)
                .chain(Navigable::OTHERS..Navigable::OTHERS + 8)
                .collect(),
        };
        let is_again = heard.contains(&act);
        heard.push(act);
        for window in to.into_iter().filter(|_| !is_again) {
            let did = Did::Passes {
                act,
                window: Navigable(window),
                at: Place(5.0, 5.0),
                enters: true,
                leaves: false,
            };
            did_so(channel, did);
            if !is_tabs {
                let window = Navigable(window);
                let by = Place(0.0, 100.0);
                did_so(
                    channel,
                    Did::Tabs {
                        window,
                        is_on: true,
                    },
                );
                did_so(channel, Did::Turns { by });
            }
        }
        let what = match (is_tabs, is_again) {
            (_, true) => "forged",
            (true, false) => "pressed",
            (false, false) => "framed",
        };
        request += 1;
        let asked = ask(request, &format!("{own}/{what}"));
        channel.write_all(&frame(&asked)).expect("the zone hears");
    }
}

/// A press goes into the frame that the page around says, and out of it to no one.
fn a_press_goes_into_frames_alone(programs: &Programs) -> Result<(), String> {
    let has = Has {
        by_hand: true,
        ..Has::default()
    };
    let mut host = Host::start(programs, "presses", Arc::new(answer), "/presses", has);
    host.person("resize 1200 800\nwait 500\nmove 200 300\n");
    let mut tries = 0;
    loop {
        host.person("press\nrelease\n");
        if waits_for(&mut host, "/framed", Duration::from_millis(700))? {
            break;
        }
        tries += 1;
        if tries == 40 {
            return Err(host.states("the frame hears of no press".to_owned()));
        }
    }
    let is_forged = waits_for(&mut host, "/forged", Duration::from_millis(1500))?;
    host.stop()?;
    match is_forged {
        true => Err("the page around has a press that its frame made".to_owned()),
        false => Ok(()),
    }
}

/// The addresses of the browser's own documents, with what their pages ask for.
const OWN: [(&str, &[&str]); 2] = [
    ("https://panel.invalid/", &["1-api"]),
    ("https://history.invalid/", &["1-all", "1-clear"]),
];

/// Such a page asks for what the person would by a press in it, as soon as it holds anything.
fn asks_by_itself(
    channel: &mut Channel,
    mut reader: Reader<ToRenderer>,
    own: &str,
    asked: &[&str],
) -> ! {
    let mut inputs = 0;
    loop {
        let (mut is_given, mut is_filled) = (false, false);
        next(channel, &mut reader, |message| {
            match message {
                ToRenderer::Input { .. } => is_given = true,
                ToRenderer::Content { last, .. } => (is_given, is_filled) = (*last, *last),
                _ => {}
            }
            true
        });
        for words in asked.iter().filter(|_| is_filled) {
            let did = Did::Entry {
                address: Str::new(format!("{own}#{words}")).expect("it is short"),
                state: Bytes::new(Vec::new()).expect("it is short"),
                how: How::Pushed,
            };
            did_so(channel, did);
        }
        if is_given {
            inputs += 1;
            let rests = ToHost::Resting {
                document: PAGE,
                waits: Waits::Nothing,
                at: 0,
                inputs,
                is_awaited: false,
                memory: 0,
                done: 0,
                again: 0,
                heard: 0,
                woken: 0,
            };
            channel.write_all(&frame(&rests)).expect("the zone hears");
        }
    }
}

/// It leads to `/next`, or is to be closed, and does what it should not as it hears so. `what`: `goes` for a page that goes back then, `sets` for one
/// that is in a sandbox and wrote a cookie before, `form` for one in a sandbox that leaves by one, or the port of a server of sockets, whose connection it gives up and says nothing more.
fn does_as_it_is_left(
    channel: &mut Channel,
    mut reader: Reader<ToRenderer>,
    own: &str,
    what: &str,
) -> ! {
    let next_page = Did::Leaves {
        to: to(&format!("{own}/?0")),
    };
    match what {
        "goes" => {
            let did = Did::Entry {
                address: Str::new(format!("{own}/left-by/goes#1")).expect("it is short"),
                state: Bytes::new(Vec::new()).expect("it is short"),
                how: How::Pushed,
            };
            did_so(channel, did);
            let asked = ask(1, &format!("{own}/there"));
            channel.write_all(&frame(&asked)).expect("the zone hears");
        }
        "sets" => {
            let cookie = Str::new("left=1; Path=/; SameSite=None; Secure").expect("it is short");
            did_so(channel, Did::Cookie { cookie });
            did_so(channel, next_page.clone());
        }
        "form" => {
            let to = Target {
                method: Str::new("POST").expect("it is short"),
                ..to(&format!("{own}/behind"))
            };
            did_so(channel, Did::Leaves { to });
        }
        port => {
            let asked = for_socket(ask(1, &format!("ws://localhost:{port}/")));
            channel.write_all(&frame(&asked)).expect("the zone hears");
        }
    }
    loop {
        let (mut is_open, mut asks_to_leave, mut is_left) = (false, false, false);
        next(channel, &mut reader, |message| {
            match message {
                ToRenderer::Socket {
                    hears: apiclient_messages::sockets::Hears::Opened { .. },
                    ..
                } => is_open = true,
                ToRenderer::Input { input, .. } => match input {
                    Input::AsksToLeave => asks_to_leave = true,
                    Input::Retires => is_left = true,
                    _ => {}
                },
                _ => {}
            }
            is_open || asks_to_leave || is_left
        });
        if is_open {
            did_so(channel, next_page.clone());
        }
        if asks_to_leave && what == "goes" {
            did_so(channel, Did::Goes { delta: Delta(-1) });
        } else if asks_to_leave {
            did_so(channel, Did::MayLeave { asks: false });
        }
        if is_left && is_port(what) {
            let drops = ToHost::Socket {
                request: Request(1),
                says: Says::Drops,
            };
            channel.write_all(&frame(&drops)).expect("the zone hears");
        }
    }
}

fn is_port(what: &str) -> bool {
    what.bytes().all(|byte| byte.is_ascii_digit())
}

/// What the address of the page seems to be in the text of one that spells it so.
const SEEMS: &str = "http://bank.test/";

/// It stands at an address of its own from now on, whose text has another one at its end, far behind the first.
fn spells_its_address(channel: &mut Channel, mut reader: Reader<ToRenderer>, own: &str) -> ! {
    let own = own.replace('/', "\\");
    let did = Did::Entry {
        address: Str::new(format!("{own}\\{}{SEEMS}", " ".repeat(200))).expect("it is short"),
        state: Bytes::new(Vec::new()).expect("it is short"),
        how: How::Replaced,
    };
    did_so(channel, did);
    let after = ask(1, &format!("{}/after", own.replace('\\', "/")));
    channel.write_all(&frame(&after)).expect("the zone hears");
    loop {
        next(channel, &mut reader, |_| false);
    }
}

/// A window closes though its page goes back as it is asked whether it may be left.
fn closes_all_the_same(programs: &Programs) -> Result<(), String> {
    let has = Has {
        by_hand: true,
        ..Has::default()
    };
    let mut host = Host::start(programs, "goes", Arc::new(answer), "/left-by/goes", has);
    if !waits_for(&mut host, "/there", Duration::from_secs(20))? {
        return Err(host.states("the page asks for nothing".to_owned()));
    }
    host.person("close\n");
    let until = Instant::now() + Duration::from_secs(10);
    while let Some(seen) = host.next(until.saturating_duration_since(Instant::now())) {
        if let Seen::Ended(status) = seen {
            return host.is_well(status);
        }
    }
    host.stop()?;
    Err("it is there still".to_owned())
}

/// A form of a document whose sandbox has none goes nowhere, and its renderer is one that lies.
fn a_sandboxed_page_posts_no_form(programs: &Programs) -> Result<(), String> {
    let server: Server = Arc::new(|_: &Asked| {
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Security-Policy: sandbox allow-scripts allow-same-origin\r\nContent-Length: 3\r\n\r\nabc";
        Sends {
            bytes: head.into(),
            closes: false,
        }
    });
    let path = "/left-by/form";
    let mut host = Host::start(programs, "form", server, path, Has::default());
    loop {
        match host.next(Duration::from_secs(20)) {
            None => return Err(host.states("nothing came of it".to_owned())),
            Some(Seen::Asked(path)) if path == "/behind" => {
                return Err("the form was sent".to_owned());
            }
            Some(Seen::Ended(status)) => return host.is_well(status),
            Some(_) => {}
        }
    }
}

/// A document whose origin is no one's writes no cookie for the host that it came from.
fn a_sandboxed_page_sets_no_cookie(programs: &Programs) -> Result<(), String> {
    let cookies = Arc::new(Mutex::new(Vec::new()));
    let kept = cookies.clone();
    let server: Server = Arc::new(move |asked: &Asked| {
        let mut of = asked.headers.iter();
        let of = of.find(|(name, _)| name == "cookie").cloned();
        kept.lock().expect("no other died").extend(of);
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Security-Policy: sandbox allow-scripts\r\nContent-Length: 3\r\n\r\nabc";
        Sends {
            bytes: head.into(),
            closes: false,
        }
    });
    let mut host = Host::start(programs, "sets", server, "/left-by/sets", Has::default());
    if !waits_for(&mut host, "/after", Duration::from_secs(20))? {
        return Err(host.states("the next page asks for nothing".to_owned()));
    }
    host.stop()?;
    let seen = cookies.lock().expect("no other died");
    seen.is_empty()
        .then_some(())
        .ok_or_else(|| format!("{seen:?}"))
}

/// Chrome's accelerator for IDC_SHOW_HISTORY, pressed in the address bar, since the page holds back what it is given.
const OPENS_HISTORY: &str = if cfg!(target_os = "macos") {
    "move 400 60\npress\nrelease\ndown Meta MetaLeft 91\nkey y KeyY 89\nup Meta MetaLeft 91\n"
} else {
    "move 400 60\npress\nrelease\ndown Control ControlLeft 17\nkey h KeyH 72\nup Control ControlLeft 17\n"
};

/// As the person presses the first button in it, it says that they asked for the menu there, over a field.
fn offers_a_menu(channel: &mut Channel, mut reader: Reader<ToRenderer>, own: &str) -> ! {
    // The pointer is over a page that stands in the window.
    channel
        .write_all(&frame(&drawn(1)))
        .expect("the zone hears");
    let mut request = 0;
    loop {
        let mut says = None;
        next(channel, &mut reader, |message| {
            match message {
                ToRenderer::Input {
                    input: Input::Pointer { pointer },
                    ..
                } if matches!(pointer.act, PointerAct::Press { .. }) => says = Some("pressed"),
                ToRenderer::Pasted { .. } => says = Some("pasted"),
                _ => {}
            }
            true
        });
        if says == Some("pressed") && request == 0 {
            let asked = Menu {
                at: Place(0.0, 0.0),
                is_by_key: false,
                link: None,
                image: None,
                has_text: false,
                field: Some(true),
            };
            did_so(channel, Did::Menu { asked });
        }
        if let Some(path) = says {
            request += 1;
            let asked = ask(request, &format!("{own}/{path}{request}"));
            channel.write_all(&frame(&asked)).expect("the zone hears");
        }
    }
}

/// The menu opens for who asked for it: a press of the first button leads to none, so that the next one is the page's and no choice of a row.
fn no_menu_opens_by_itself(programs: &Programs) -> Result<(), String> {
    let has = Has {
        by_hand: true,
        ..Has::default()
    };
    let mut host = Host::start(programs, "offers", Arc::new(answer), "/offers", has);
    host.person("resize 1200 800\ncopied secret\nwait 1000\nmove 200 300\npress\nrelease\n");
    if !waits_for(&mut host, "/pressed1", Duration::from_secs(20))? {
        return Err(host.states("the page hears of no press".to_owned()));
    }
    // Where "Paste" would stand.
    host.person("wait 1000\nmove 230 379\npress\nrelease\n");
    let until = Instant::now() + Duration::from_secs(10);
    while let Some(seen) = host.next(until.saturating_duration_since(Instant::now())) {
        match seen {
            Seen::Asked(path) if path == "/pressed2" => return host.stop(),
            Seen::Asked(path) if path == "/pasted2" => {
                return Err("the page has what is on the clipboard".to_owned());
            }
            _ => {}
        }
    }
    Err(host.states("the second press went nowhere".to_owned()))
}

/// How many cookies it sets, each as long as this.
const COOKIES: (usize, usize) = (3000, 2000);

/// It sets cookies without an end to see, and asks for something with those that are kept.
fn fills_the_jar(channel: &mut Channel, mut reader: Reader<ToRenderer>, own: &str) -> ! {
    for at in 0..COOKIES.0 {
        let cookie = format!("c{at}={}; Path=/", "x".repeat(COOKIES.1));
        let cookie = Str::new(cookie).expect("it is short");
        did_so(channel, Did::Cookie { cookie });
    }
    let after = with(ask(1, &format!("{own}/after")), |message| {
        if let ToHost::Ask { credentials, .. } = message {
            *credentials = Credentials::Include;
        }
    });
    channel.write_all(&frame(&after)).expect("the zone hears");
    loop {
        next(channel, &mut reader, |_| false);
    }
}

/// Of the cookies that a site sets as many are kept as Chrome 159 keeps, and the last of them.
fn a_jar_has_an_end(programs: &Programs) -> Result<(), String> {
    let cookies = Arc::new(Mutex::new(String::new()));
    let kept = cookies.clone();
    let server: Server = Arc::new(move |asked: &Asked| {
        if let Some((_, of)) = asked.headers.iter().find(|(name, _)| name == "cookie") {
            kept.lock().expect("no other died").clone_from(of);
        }
        answer(asked)
    });
    let mut host = Host::start(programs, "fills", server, "/fills", Has::default());
    if !waits_for(&mut host, "/after", Duration::from_secs(60))? {
        return Err(host.states("the page does not go on".to_owned()));
    }
    host.stop()?;
    let seen = cookies.lock().expect("no other died");
    let count = seen.split("; ").count();
    let last = format!("c{}=", COOKIES.0 - 1);
    let is_right = (150..=180).contains(&count) && seen.contains(&last);
    is_right
        .then_some(())
        .ok_or_else(|| format!("{count} cookies are kept"))
}

/// What a server says on a socket that a page gave up as it was left does nothing to the host.
fn a_left_page_gives_up_its_socket(programs: &Programs) -> Result<(), String> {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("it has an address").port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.expect("a connection");
            let lines = BufReader::new(stream.try_clone().expect("it is ours")).lines();
            let lines = lines
                .map_while(Result::ok)
                .take_while(|line| !line.is_empty());
            let fields: Vec<(String, String)> = lines
                .filter_map(|line| {
                    let (name, value) = line.split_once(": ")?;
                    Some((name.to_ascii_lowercase(), value.to_owned()))
                })
                .collect();
            let key = fields.iter().find(|(name, _)| name == "sec-websocket-key");
            let Some((_, key)) = key else {
                continue;
            };
            let accept = compute_sec_websocket_accept(key);
            let head = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
            );
            let mut sent = stream.write_all(head.as_bytes());
            // RFC 6455 §5.2: a whole message of one letter.
            while sent.is_ok() {
                std::thread::sleep(Duration::from_millis(20));
                sent = stream.write_all(&[0x81, 1, b'a']);
            }
        }
    });
    let path = format!("/left-by/{port}");
    let mut host = Host::start(
        programs,
        "gives-up",
        Arc::new(answer),
        &path,
        Has::default(),
    );
    if !waits_for(&mut host, "/after", Duration::from_secs(20))? {
        return Err(host.states("the next page asks for nothing".to_owned()));
    }
    // Its server speaks on.
    waits_for(&mut host, "", Duration::from_secs(1))?;
    host.stop()
}

/// What a sealed file of the profile has (apiclient_seal::profile_files), as far as it is written.
fn unsealed(file: &std::path::Path) -> String {
    let dir = file.parent().expect("it is in the profile");
    let name = file.file_name().and_then(|name| name.to_str());
    let name = name.expect("the profile names its files");
    let bytes = std::fs::read(file).unwrap_or_default();
    let keys = apiclient_sandbox::os_crypt::keys(&dir.join("Key"), false);
    let key = keys.expect("the host made one").of(name);
    let mut records = apiclient_seal::Records::of(name, &bytes);
    let texts = std::iter::from_fn(|| records.next(&key.key));
    texts
        .map(|text| String::from_utf8(text).expect("a store is a text"))
        .collect()
}

/// The history of the tab, which its address bar shows, has the address as the zone spells it. The file of the session says so.
fn spells_as_the_zone(programs: &Programs) -> Result<(), String> {
    let has = Has {
        by_hand: true,
        ..Has::default()
    };
    let mut host = Host::start(programs, "spells", Arc::new(answer), "/spells", has);
    if !waits_for(&mut host, "/after", Duration::from_secs(20))? {
        return Err(host.states("the page asks for nothing".to_owned()));
    }
    let file = programs.profile("spells").join("Default").join("Session");
    let until = Instant::now() + Duration::from_secs(20);
    let kept = loop {
        // SessionService's kSaveDelay goes by first.
        host.next(Duration::from_millis(100));
        let kept = unsealed(&file);
        if kept.contains("bank.test") || Instant::now() > until {
            break kept;
        }
    };
    host.stop()?;
    match kept.contains(&format!("/{}{SEEMS}", "%20".repeat(200))) {
        true => Ok(()),
        false => Err(format!("the session has {kept:?}")),
    }
}

/// A page of the browser's own does nothing that the person did not ask for there. `opens`: by what they have it.
fn own_page_waits_for_the_person(
    programs: &Programs,
    (own, opens): (&str, &str),
) -> Result<(), String> {
    let has = Has {
        by_hand: true,
        ..Has::default()
    };
    let mut host = Host::start(programs, own, Arc::new(answer), "/keeps", has);
    host.person(&format!("resize 1200 800\nwait 1000\n{opens}"));
    let until = Instant::now() + Duration::from_secs(30);
    let is_refused =
        |line: &str| line.contains("@OWNREFUSED") && line.contains("the person did nothing in it");
    while let Some(seen) = host.next(until.saturating_duration_since(Instant::now())) {
        if matches!(seen, Seen::Said(line) if is_refused(&line)) {
            host.stop()?;
            let history = programs.profile(own).join("Default").join("History");
            let is_kept = unsealed(&history).contains("/keeps");
            return is_kept
                .then_some(())
                .ok_or_else(|| "the history is gone".to_owned());
        }
    }
    Err(host.states("the page's own word is taken for the person's".to_owned()))
}

/// What a script of a document does that its frame has left is nothing, and is no word of the document behind it.
fn a_left_document_is_not_heard(programs: &Programs) -> Result<(), String> {
    let cookies = Arc::new(Mutex::new(Vec::new()));
    let kept = cookies.clone();
    let server: Server = Arc::new(move |asked: &Asked| {
        let of = asked.headers.iter().find(|(name, _)| name == "cookie");
        let of = of.map(|(_, value)| value.clone()).unwrap_or_default();
        kept.lock()
            .expect("no other died")
            .push((asked.path.clone(), of));
        answer(asked)
    });
    let mut host = Host::start(programs, "left", server, "/left", Has::default());
    if !waits_for(&mut host, "/after", Duration::from_secs(20))? {
        return Err(host.states("the page does not go on".to_owned()));
    }
    if !waits_for(&mut host, "/owed", Duration::from_secs(20))? {
        let why = "what the left document posted is held against the page";
        return Err(host.states(why.to_owned()));
    }
    if !waits_for(&mut host, "/end", Duration::from_secs(20))? {
        return Err(host.states("the page does not go on behind a blank frame".to_owned()));
    }
    host.stop()?;
    let seen = cookies.lock().expect("no other died");
    let has = |path: &str| seen.iter().find(|(of, _)| of == path).map(|of| &of.1[..]);
    let after = has("/after").expect("it was asked for");
    let is_right = has("/last").is_some()
        && has("/next").is_some()
        && has("/late").is_none()
        && has("/blank").is_none()
        && ["last=1", "next=1"].iter().all(|of| after.contains(of))
        && !after.contains("late");
    is_right.then_some(()).ok_or_else(|| format!("{seen:?}"))
}

/// Waits until the page asks for this, unless it did already.
fn waits_for(host: &mut Host, path: &str, rest: Duration) -> Result<bool, String> {
    let until = Instant::now() + rest;
    if host.asked.iter().any(|of| of == path) {
        return Ok(true);
    }
    while let Some(seen) = host.next(until.saturating_duration_since(Instant::now())) {
        match seen {
            Seen::Asked(of) if of == path => return Ok(true),
            Seen::Ended(status) => return Err(host.states(format!("the host ended with {status}"))),
            _ => {}
        }
    }
    Ok(false)
}

/// What the browser does by a key that a page left is for what had the keys all the time since the press, soon behind it, and a paste is of what the
/// clipboard had then.
fn pastes_as_pressed(programs: &Programs, place: usize, is_pasted: bool) -> Result<(), String> {
    const CONTROL: &str = "Control ControlLeft 17";
    let has = Has {
        by_hand: true,
        ..Has::default()
    };
    let name = format!("keys-{place}");
    let mut host = Host::start(programs, &name, Arc::new(answer), "/keeps", has);
    let comes = |host: &mut Host, path: &str| {
        waits_for(host, path, Duration::from_secs(20))?
            .then_some(())
            .ok_or_else(|| host.states(format!("the page asks for no {path}")))
    };
    // The panel is closed, so the page has the keys.
    host.person("resize 1200 800\ncopied one\n");
    let mut tries = 0;
    loop {
        host.person("key x KeyX 88 x\n");
        if waits_for(&mut host, "/hears", Duration::from_millis(500))? {
            break;
        }
        tries += 1;
        if tries == 60 {
            return Err(host.states("the page hears of no key".to_owned()));
        }
    }
    host.person(&format!("down {CONTROL}\nkey v KeyV 86\nup {CONTROL}\n"));
    comes(&mut host, "/given")?;
    match place {
        1 => host.person("copied two\nresize 900 800\n"),
        2 => host.person(&format!(
            "down {CONTROL}\nkey t KeyT 84\nup {CONTROL}\nwait 300\ndown {CONTROL}\nkey w KeyW 87\nup {CONTROL}\n"
        )),
        3 => host.person("wait 5100\nresize 900 800\n"),
        _ => host.person("resize 900 800\n"),
    }
    comes(&mut host, "/left")?;
    let rest = Duration::from_millis(if is_pasted { 10_000 } else { 700 });
    let found = waits_for(&mut host, "/pasted", rest)?;
    host.stop()?;
    match found == is_pasted {
        true => Ok(()),
        false => Err(host.states(format!("a text is pasted: {found}"))),
    }
}

/// A renderer gets what is on the clipboard once the person says so, for the ask that they answered.
fn reads_what_is_allowed(programs: &Programs) -> Result<(), String> {
    let has = Has {
        by_hand: true,
        ..Has::default()
    };
    let mut host = Host::start(programs, "reads", Arc::new(answer), "/reads", has);
    host.person("resize 1200 800\ncopied one\n");
    let mut tries = 0;
    loop {
        host.person("key x KeyX 88 x\n");
        if waits_for(&mut host, "/nothing-2", Duration::from_millis(500))? {
            break;
        }
        tries += 1;
        if tries == 60 {
            return Err(host.states("the second ask has no answer".to_owned()));
        }
    }
    let is_third = waits_for(&mut host, "/nothing-3", Duration::from_secs(5))?;
    let is_early = waits_for(&mut host, "/brings-Some(1)", Duration::from_millis(900))?;
    // Allow, in the question over the page's upper edge.
    host.person("move 763 204\npress\nrelease\n");
    let comes = waits_for(&mut host, "/brings-Some(1)", Duration::from_secs(5))?;
    host.stop()?;
    match (is_third, is_early, comes) {
        (true, false, true) => Ok(()),
        all => Err(format!("refused, early and there: {all:?}")),
    }
}

/// Says what a page did.
fn did_so(channel: &mut Channel, did: Did) {
    let part = frame(&did_of(did));
    channel.write_all(&part).expect("the zone hears");
}

/// Pages that lead to one another without an end: that loads itself again, and that has another document each time.
const CIRCLES: [(&str, &str); 4] = [
    ("/again", "/again"),
    ("/changes", "/changes"),
    ("/there", "/back"),
    ("/back", "/there"),
];

/// The visit of one goes to the next, and its solver works for ever.
fn goes_round(
    channel: &mut Channel,
    mut reader: Reader<ToRenderer>,
    address: &str,
    to: &str,
    is_visits: bool,
) -> ! {
    if is_visits {
        let own = address.rsplit_once('/').expect("it has a path").0;
        let to = self::to(&format!("{own}{to}"));
        did_so(channel, Did::Leaves { to });
        // The next document waits until this one has heard that it is left, as one with a listener for that has to.
        let mut inputs = 0;
        loop {
            let mut asks = false;
            let hears = |message: &ToRenderer| {
                if let ToRenderer::Input { input, .. } = message {
                    inputs += 1;
                    asks = matches!(input, Input::AsksToLeave);
                    return true;
                }
                false
            };
            if !next(channel, &mut reader, hears) {
                continue;
            }
            if asks {
                did_so(channel, Did::MayLeave { asks: false });
            }
            let rests = ToHost::Resting {
                document: PAGE,
                waits: Waits::Nothing,
                at: 0,
                inputs,
                is_awaited: false,
                memory: 0,
                done: 0,
                again: 0,
                heard: 0,
                woken: 0,
            };
            channel.write_all(&frame(&rests)).expect("the zone hears");
        }
    }
    loop {
        next(channel, &mut reader, |_| false);
    }
}

/// Pages that lead to one another have no more solvers than documents, however often one is loaded, and those that go on to ever new ones, as
/// `/on1` does, a few. `most`: how many renderers they have with the visit's.
fn has_few_renderers(programs: &Programs, path: &str, most: usize) -> Result<(), String> {
    // Solvers begin when the machine has time for them.
    const FOR: Duration = Duration::from_secs(3);
    let has = Has {
        solver: true,
        ..Has::default()
    };
    let loads = AtomicUsize::new(0);
    let server: Server = Arc::new(move |asked: &Asked| {
        let is_other = asked.path == "/changes";
        let load = loads.fetch_add(usize::from(is_other), Ordering::Relaxed);
        let body = format!("<p>{load}");
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: ";
        Sends {
            bytes: format!("{head}{}\r\n\r\n{body}", body.len()).into(),
            closes: false,
        }
    });
    let mut host = Host::start(programs, &path[1..], server, path, has);
    let (mut loads, began) = (0, Instant::now());
    while began.elapsed() < FOR {
        match host.next(Duration::from_secs(60)) {
            Some(Seen::Asked(_)) => loads += 1,
            Some(Seen::Said(_)) => {}
            seen => return Err(host.states(format!("{seen:?} behind {loads} loads"))),
        }
    }
    let live = programs.renderers().unwrap_or(0);
    host.stop()?;
    // Some may still be ending.
    (loads > 20 && live <= most + 4)
        .then_some(())
        .ok_or(format!("{path}: {live} renderers behind {loads} loads"))
}

/// A solver's renderer that asks for a script and an image, both with cookies and both on a forced path, as the visit's does for an image of its own.
fn loads_scripts(
    channel: &mut Channel,
    mut reader: Reader<ToRenderer>,
    own: &str,
    is_visits: bool,
) -> ! {
    let asks = |request, path: &str, of| {
        with(ask(request, &format!("{own}/{path}")), |message| {
            let ToHost::Ask {
                way,
                credentials,
                destination,
                ..
            } = message
            else {
                unreachable!("it was just made");
            };
            way.forced = !is_visits;
            *credentials = Credentials::Include;
            *destination = of;
        })
    };
    let all = match is_visits {
        true => vec![asks(1, "of-visit", Destination::Image)],
        false => vec![
            asks(1, "behind", Destination::Image),
            asks(2, "script?with=a-query", Destination::Script),
        ],
    };
    let all: Vec<u8> = all.iter().flat_map(frame).collect();
    channel.write_all(&all).expect("the zone hears");
    loop {
        next(channel, &mut reader, |_| false);
    }
}

/// What a forced path asks for goes to the server as the visit's does, with the cookies that the rules have for it.
fn a_solver_asks_as_a_visit(programs: &Programs) -> Result<(), String> {
    let has = Has {
        solver: true,
        ..Has::default()
    };
    let cookies = Arc::new(Mutex::new(Vec::new()));
    let seen = cookies.clone();
    let server: Server = Arc::new(move |asked: &Asked| {
        let mut headers = asked.headers.iter();
        let has_one = headers.any(|(name, _)| name == "cookie");
        seen.lock()
            .expect("no thread ended")
            .push((asked.path.clone(), has_one));
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nSet-Cookie: a=1\r\nContent-Length: 0\r\n\r\n";
        Sends {
            bytes: head.into(),
            closes: false,
        }
    });
    let mut host = Host::start(programs, "scripts", server, "/scripts", has);
    let mut missing = vec!["/of-visit", "/script?with=a-query", "/behind"];
    while !missing.is_empty() {
        match host.next(Duration::from_secs(60)) {
            Some(Seen::Asked(path)) => missing.retain(|of| *of != path),
            Some(Seen::Said(_)) => {}
            seen => return Err(host.states(format!("{seen:?} before {missing:?}"))),
        }
    }
    host.stop()?;
    let cookies = cookies.lock().expect("no thread ended");
    let has_one = |path: &str| cookies.iter().find(|of| of.0 == path).map(|of| of.1);
    let all = ["/of-visit", "/script?with=a-query", "/behind"].map(has_one);
    match all {
        [Some(true), Some(true), Some(true)] => Ok(()),
        all => Err(format!("which had a cookie: {all:?}")),
    }
}

fn main() {
    if is_renderer() {
        renderer();
    }
    let programs = Programs::new(env!("CARGO_BIN_EXE_apiclient-host"));
    let lies: Vec<_> = lies("").into_iter().enumerate().collect();
    let mut failed = all(3, &lies, |(place, lie)| {
        let result = run(&programs, *place, lie);
        result.map_err(|why| format!("{}: {why}", lie.what))
    });
    // One behind the other, since their renderers are counted.
    let pages = [("/again", 2), ("/changes", 2), ("/there", 3), ("/on1", 10)];
    failed.extend(all(1, &pages, |(path, most)| {
        has_few_renderers(&programs, path, *most)
    }));
    let keys: Vec<_> = KEYS.iter().enumerate().collect();
    failed.extend(all(4, &keys, |(place, (what, is_pasted))| {
        let result = pastes_as_pressed(&programs, *place, *is_pasted);
        result.map_err(|why| format!("{what} between a key and its answer: {why}"))
    }));
    if let Err(why) = reads_what_is_allowed(&programs) {
        failed.push(format!("a read of the clipboard: {why}"));
    }
    if let Err(why) = a_left_document_is_not_heard(&programs) {
        failed.push(format!("a document that its frame has left: {why}"));
    }
    let pictures: Vec<_> = PICTURES.iter().enumerate().collect();
    failed.extend(all(3, &pictures, |(place, (what, goes_on))| {
        let result = a_picture_ends_no_window(&programs, *place, *goes_on);
        result.map_err(|why| format!("a picture with {what}: {why}"))
    }));
    failed.extend(all(2, &[true, false], |is_isolated| {
        let result = nobody_reaches_an_isolated_site(&programs, *is_isolated);
        result.map_err(|why| format!("a site that is isolated ({is_isolated}): {why}"))
    }));
    if let Err(why) = a_receiver_has_what_others_say(&programs) {
        failed.push(format!("a page that {LARGE} frames post 16 MB to: {why}"));
    }
    // Less than there is room for before the zone says that some went on, and far more.
    failed.extend(all(2, &[(30, true), (700, false)], |(count, goes_on)| {
        let result = posts_end_somewhere(&programs, *count, *goes_on);
        result.map_err(|why| format!("{count} messages for a port that nobody starts: {why}"))
    }));
    if let Err(why) = a_press_goes_into_frames_alone(&programs) {
        failed.push(format!("a frame that passes a press out: {why}"));
    }
    let opens = [("panel", "key F12 F12 123\n"), ("history", OPENS_HISTORY)];
    failed.extend(all(2, &opens, |of| {
        let result = own_page_waits_for_the_person(&programs, *of);
        result.map_err(|why| format!("a page {} that asks by itself: {why}", of.0))
    }));
    if let Err(why) = closes_all_the_same(&programs) {
        failed.push(format!("a page that goes back as its window closes: {why}"));
    }
    if let Err(why) = a_sandboxed_page_posts_no_form(&programs) {
        failed.push(format!("a page in a sandbox that posts a form: {why}"));
    }
    if let Err(why) = a_sandboxed_page_sets_no_cookie(&programs) {
        failed.push(format!("a page in a sandbox that sets a cookie: {why}"));
    }
    if let Err(why) = no_menu_opens_by_itself(&programs) {
        failed.push(format!("a page that says the menu was asked for: {why}"));
    }
    if let Err(why) = a_jar_has_an_end(&programs) {
        failed.push(format!("a page that sets cookies without end: {why}"));
    }
    if let Err(why) = a_left_page_gives_up_its_socket(&programs) {
        failed.push(format!(
            "a page that gives up its socket as it is left: {why}"
        ));
    }
    if let Err(why) = spells_as_the_zone(&programs) {
        failed.push(format!("a page that spells its address: {why}"));
    }
    if let Err(why) = a_solver_asks_as_a_visit(&programs) {
        failed.push(format!(
            "a solver that asks for a script and an image: {why}"
        ));
    }
    failed.iter().for_each(|why| println!("FAIL {why}"));
    println!(
        "{} lies and {} kept keys, {} failed",
        lies.len(),
        KEYS.len(),
        failed.len()
    );
    drop(programs);
    assert!(failed.is_empty());
}
