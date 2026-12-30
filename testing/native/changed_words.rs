//! The renderer with some of its messages changed by chance, against the whole host: one left out, said twice or later, with another number,
//! another document or another byte, or one that it never said. The page has it do all that the zone answers. A host may end such a renderer, and
//! never itself.
//!
//! A seed says the changes, each by the place of the message that it is of. Of a run that ends the host the fewest that still do are looked for and
//! stated; what stands for good goes to lying_renderer.rs.
//!
//!   cargo test --workspace --test changed_words -- [--seed <number>] [--seconds <number>] [--changes <changes>]
//!
//! A page with no change comes first, and has to come to the end of its script. With `--changes` what the server and the test see of the one run is shown.

// The others that use it need more of it.
#[allow(dead_code)]
#[path = "hosts.rs"]
mod hosts;

use apiclient_messages::caches::{Head, Kind};
use apiclient_messages::fonts::File;
use apiclient_messages::ports::{Does, Goes, Port};
use apiclient_messages::records::Long;
use apiclient_messages::service_workers;
use apiclient_messages::sockets::Says;
use apiclient_messages::standing::{self, Connects, Stands};
use apiclient_messages::visit::{
    Area, Bounds, Delta, Did, Disposition, How, LONGEST, Owner, Place, Size, Target, Window, Zoom,
};
use apiclient_messages::windows::{self, Navigable, Post, To};
use apiclient_messages::{
    Bytes, Credentials, Document, Field, List, On, Piece, Request, Str, ToHost, VisitIs, Waits,
    frame,
};
use apiclient_net_stack::websockets::websocket_basic_handshake_stream::compute_sec_websocket_accept;
use apiclient_sandbox::Channel;
use hosts::{Asked, Chance, Has, Host, Programs, Seen, Sends, Server, all, is_renderer};
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How many runs there are where no time is said.
const RUNS: u64 = 60;
/// How long nothing comes of a host before it is asked to end, behind a change that the page waits for.
const REST: Duration = Duration::from_millis(1200);
/// How long a page is let run that never rests: one may be changed to load itself again for ever.
const MOST: Duration = Duration::from_secs(5);
/// The messages of a run that may be changed: a solver says about as many of the page.
const MESSAGES: usize = 480;

type Text = Str<LONGEST>;

/// What becomes of the message at a place, with a number that says how.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Change {
    /// It is not said.
    Drops,
    Twice,
    /// It stands behind so many of the next.
    Later,
    /// It is said behind the next `Resting`.
    Behind,
    /// It names another request.
    Number,
    Document,
    /// One of its bytes is another, where it is a message all the same.
    Byte,
    /// One that it did not say stands before it.
    Says,
    /// The process ends there.
    Ends,
}

use Change::{
    Behind, Byte, Document as OfDocument, Drops, Ends, Later, Number, Says as Adds, Twice,
};

const CHANGES: [Change; 9] = [
    Drops, Twice, Later, Behind, Number, OfDocument, Byte, Adds, Ends,
];

/// The changes of a run, as its address has them: `place.change.how`, each behind a comma.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Changes(Vec<(usize, Change, u64)>);

impl Changes {
    fn of(seed: u64) -> Changes {
        let mut chance = Chance(seed);
        // Most bytes of a record change nothing that the conversation judges, so a fourth of all runs changes many of them.
        let is_bytes = chance.below(4) == 0;
        let count = if is_bytes { 20 } else { 1 + chance.below(6) };
        let one = |_| {
            let most = chance.one(&[MESSAGES / 8, MESSAGES / 3, MESSAGES]);
            let place = chance.below(most);
            // An end takes what stands behind it, so it is one of few.
            let kinds = if chance.below(6) == 0 {
                CHANGES.len()
            } else {
                CHANGES.len() - 1
            };
            (
                place,
                if is_bytes {
                    Byte
                } else {
                    CHANGES[chance.below(kinds)]
                },
                chance.next() >> 40,
            )
        };
        Changes((0..count).map(one).collect())
    }

    fn written(&self) -> String {
        let one = |(place, change, how): &(usize, Change, u64)| {
            let kind = CHANGES.iter().position(|of| of == change);
            format!("{place}.{}.{how}", kind.expect("it is one of them"))
        };
        self.0.iter().map(one).collect::<Vec<_>>().join(",")
    }

    fn read(text: &str) -> Changes {
        let one = |of: &str| {
            let mut parts = of
                .split('.')
                .map(|part| part.parse::<u64>().expect("a number"));
            let mut next = || parts.next().expect("three of them");
            (next() as usize, CHANGES[next() as usize], next())
        };
        Changes(
            text.split(',')
                .filter(|of| !of.is_empty())
                .map(one)
                .collect(),
        )
    }
}

/// What the renderer in this process says, on its way.
struct Mouth {
    /// None until the page's first request says them.
    changes: Option<Changes>,
    /// How many messages there were since.
    count: usize,
    /// Those that wait, each with how many are to come before it, and none for one that waits for a rest.
    held: Vec<(Option<usize>, ToHost)>,
    /// The last request.
    last: u32,
    /// The document whose script ran.
    ran: Option<Document>,
    /// Places that were changed since, to be said where no longer message is under way.
    places: Vec<String>,
    is_under_way: bool,
}

static MOUTH: Mutex<Mouth> = Mutex::new(Mouth {
    changes: None,
    count: 0,
    held: Vec::new(),
    last: 0,
    ran: None,
    places: Vec::new(),
    is_under_way: false,
});

/// What the page's script alone asks for.
const OF_SCRIPT: &str = "/moves";

/// The word before the place of a change that was made after the page's script ran, as something that is not built. The host says each once.
const CHANGED: &str = "changed: ";

/// Which of the zone's places hears this message, by its kind and that of what it has in it.
fn place(message: &ToHost) -> String {
    let kind = |of: String| {
        let end = of.find(|c: char| !c.is_alphanumeric());
        of[..end.unwrap_or(of.len())].to_owned()
    };
    let of = kind(format!("{message:?}"));
    let long = match message {
        ToHost::Part { bytes, .. } => Piece::whole::<Long>(bytes).ok(),
        _ => None,
    };
    match (message, long) {
        (_, Some(Long::Did { did, .. })) => format!("{of} {}", kind(format!("{did:?}"))),
        (_, Some(long)) => format!("{of} {}", kind(format!("{long:?}"))),
        (ToHost::Ask { destination, .. }, _) => {
            format!("{of} {}", kind(format!("{destination:?}")))
        }
        _ => of,
    }
}

/// A number near to this one, or far off.
fn other(number: u32, how: u64) -> u32 {
    match how % 8 {
        0 => 0,
        1 => u32::MAX,
        2 => number.wrapping_add(1),
        3 => 1,
        more => number.saturating_sub(more as u32 - 3),
    }
}

/// The same message of another request or question.
fn with_number(mut message: ToHost, how: u64) -> ToHost {
    match &mut message {
        ToHost::Ask { request, .. }
        | ToHost::AskGuard { request, .. }
        | ToHost::AskHeader { request, .. }
        | ToHost::AskBytes { request, .. }
        | ToHost::FrameGone { request, .. }
        | ToHost::FrameSized { request, .. }
        | ToHost::Socket { request, .. }
        | ToHost::Cancel { request }
        | ToHost::Taken { request, .. } => request.0 = other(request.0, how),
        ToHost::AskFace { ask, .. } => *ask = other(*ask, how),
        ToHost::AskFont { file } => *file = File(other(file.0, how)),
        ToHost::Resting { inputs, .. } => *inputs = other(*inputs, how),
        _ => {}
    }
    message
}

fn with_document(mut message: ToHost, how: u64) -> ToHost {
    match &mut message {
        ToHost::Gap { document, .. }
        | ToHost::Threw { document, .. }
        | ToHost::Resting { document, .. }
        | ToHost::Ask { document, .. }
        | ToHost::Part { document, .. }
        | ToHost::Drawn { document, .. }
        | ToHost::FrameGone { document, .. }
        | ToHost::FrameSized { document, .. } => {
            *document = Document([0, 1, 2, 3, u32::MAX][how as usize % 5]);
        }
        _ => {}
    }
    message
}

/// The same with one of its bytes changed: mostly to a small number, which chooses among what a field may be.
/// Of what is longer than a message, one is changed that is still one of it.
fn with_byte(message: ToHost, how: u64) -> ToHost {
    if let ToHost::Part {
        document,
        bytes,
        last,
    } = &message
        && let Ok(long) = Piece::whole::<Long>(bytes)
        && let Some(bytes) = other_byte(&long, how).bytes()
        && let Some(bytes) = Bytes::new(bytes)
    {
        return ToHost::Part {
            document: *document,
            bytes,
            last: *last,
        };
    }
    other_byte(&message, how)
}

fn other_byte<T: Field + Clone + PartialEq>(message: &T, how: u64) -> T {
    let mut bytes = Vec::new();
    message.write(&mut bytes);
    let mut chance = Chance(how);
    for _ in 0..64 {
        let at = chance.below(bytes.len());
        let to = if chance.below(3) == 0 {
            chance.next() as u8
        } else {
            chance.below(15) as u8
        };
        let was = std::mem::replace(&mut bytes[at], to);
        match Piece::whole::<T>(&bytes) {
            Ok(changed) if changed != *message => return changed,
            _ => bytes[at] = was,
        }
    }
    message.clone()
}

/// What a service worker says that none said, or a page that is none.
fn of_service(chance: &mut Chance) -> service_workers::Says {
    use service_workers::{Handles, Of, Says};
    let (number, is) = (chance.one(&[0, 1, 2, 3, u32::MAX]), chance.below(2) == 0);
    let head = Head {
        kind: chance.one(&[
            Kind::Basic,
            Kind::Cors,
            Kind::Default,
            Kind::Error,
            Kind::Opaque,
        ]),
        address: Str::new(chance.one(&["", "http://localhost/a", "a"])).expect("short"),
        redirected: is,
        status: chance.one(&[0, 200, 204, 301, 999, u32::MAX]),
        status_text: Bytes::new(*b"a\r\n").expect("short"),
        headers: List::new(Vec::new()).expect("it is short"),
    };
    match chance.below(10) {
        0 => Says::Runs {
            is_good: is,
            handles: Handles {
                install: is,
                activate: !is,
                fetch: true,
                is_empty: false,
                message: true,
            },
        },
        1 => Says::Fails,
        2 | 3 => Says::Ends {
            number,
            is_good: is,
        },
        4 => Says::Passes {
            number,
            is_prevented: is,
        },
        5 => Says::Body {
            number,
            bytes: Bytes::new(*b"abc").expect("short"),
        },
        6 => Says::Whole {
            number,
            is_good: is,
        },
        7 => Says::FailsFor { number },
        _ => Says::Answers {
            number,
            of: match chance.below(3) {
                0 => Of::Reply {
                    request: Request(number),
                },
                1 => Of::Entry { entry: number },
                _ => Of::Made { head },
            },
            has_body: is,
        },
    }
}

/// What a visit did that no page did.
fn did(chance: &mut Chance) -> Did {
    let mut text = |of: &[&str]| Text::new(chance.one(of)).expect("short");
    let addresses = [
        "",
        "a",
        "http://",
        "data:,a",
        "about:blank",
        "ftp://localhost/",
        "/b",
        "http://far.test/",
        "http://localhost/",
    ];
    let address = text(&addresses);
    let words = text(&[
        "",
        "a=b",
        "=",
        "a=b; domain=test; path=/; max-age=9999999999999999999",
        "\u{0}",
        "\u{10ffff}",
    ]);
    let delta = Delta(chance.one(&[0, 1, -1, 9, i32::MIN, i32::MAX]));
    let bounds = Bounds {
        left: chance.one(&[0, -1, i32::MIN, i32::MAX]),
        top: chance.one(&[0, -1, i32::MIN, i32::MAX]),
        width: chance.one(&[0, 1, 300, u32::MAX]),
        height: chance.one(&[0, 1, 300, u32::MAX]),
    };
    match chance.below(18) {
        16 | 17 => Did::Service {
            says: of_service(chance),
        },
        0 => Did::Title { title: words },
        1..=3 => Did::Entry {
            address,
            state: Bytes::new(*b"a").expect("short"),
            how: chance.one(&[How::Pushed, How::Replaced, How::Went { delta }]),
        },
        4 => Did::Cookie { cookie: words },
        5 => Did::Stored {
            area: chance.one(&[Area::Local, Area::Session]),
            key: chance.one(&[None, Some(words.clone())]),
            value: chance.one(&[None, Some(words)]),
        },
        6 => Did::Reloads,
        7 | 8 => Did::Goes { delta },
        9 => Did::Icon { address },
        11 | 12 => {
            let window = Navigable(chance.one(&[0, 1, 2, 1 << 31, (1 << 31) + 1]));
            let is = chance.below(2) == 0;
            match chance.below(13) {
                12 => Did::FrameStands {
                    window,
                    address,
                    text: Bytes::new(*b"a").expect("short"),
                    replaces: is,
                },
                9 => Did::Places { bounds },
                4 => Did::Captures { is_held: is },
                5 => Did::Closes { window },
                6 => Did::LeavesKey { act: window.0 },
                7 => Did::LeavesWheel { act: window.0 },
                8 => Did::HadKey { act: window.0 },
                11 => Did::HadPing { number: window.0 },
                10 => Did::Under {
                    link: Str::cut(&address),
                    title: Str::cut("a\u{202e}title\nof two lines"),
                },
                0 => Did::Focuses {
                    window,
                    is_left: is,
                },
                1 => Did::Tabs { window, is_on: is },
                2 => Did::Passes {
                    act: chance.one(&[0, 1, 2, 9, u32::MAX]),
                    window,
                    at: Place(-1.0, chance.one(&[0.5, f64::MAX])),
                    enters: is,
                    leaves: !is,
                },
                _ => Did::Turns {
                    by: Place(0.0, chance.one(&[-50.0, 0.5, f64::MAX])),
                },
            }
        }
        14 => Did::Worker {
            does: chance.one(&[standing::Does::Fails, standing::Does::Closes]),
        },
        15 => Did::Connects {
            to: Connects {
                worker: Stands {
                    address,
                    name: words,
                    is_module: chance.below(2) == 0,
                    credentials: Credentials::SameOrigin,
                    is_without_same_site: chance.below(2) == 0,
                    extended_lifetime: chance.below(2) == 0,
                    policies: List::new(Vec::new()).expect("it is short"),
                    script: None,
                },
                port: Goes {
                    port: Port(chance.one(&[0, 1, 2, 1 << 31, (1 << 31) + 1])),
                    is_new: chance.below(2) == 0,
                    heard: chance.one(&[0, 1, u32::MAX]),
                },
            },
        },
        10 => Did::Loaded,
        _ => Did::Leaves {
            to: Target {
                method: Str::new(chance.one(&["GET", "POST", "", "a b", "CONNECT"]))
                    .expect("short"),
                address,
                headers: List::new(Vec::new()).expect("it is short"),
                body: chance.one(&[None, Some(Bytes::new(*b"a").expect("short"))]),
                replaces: chance.below(2) == 0,
                window: Text::new(chance.one(&["", "", "_blank"])).expect("short"),
                policy: Str::new(chance.one(&["", "a", "no-referrer"])).expect("short"),
                download: (chance.below(4) == 0).then(|| Str::new("a.txt").expect("it is short")),
                stands: [Disposition::Front, Disposition::Behind, Disposition::Window]
                    [chance.below(3)],
                popup: (chance.below(2) == 0).then_some(bounds),
                other: chance
                    .one(&[None, Some(0), Some(1), Some(1 << 31), Some((1 << 31) + 1)])
                    .map(Navigable),
                is_of_link: chance.below(2) == 0,
                is_of_form: chance.below(2) == 0,
            },
        },
    }
}

fn long(document: Document, did: Did) -> ToHost {
    long_at(document, 0, did)
}

fn long_at(document: Document, at: u32, did: Did) -> ToHost {
    let bytes = Long::Did { at, did }.bytes().expect("it is short");
    ToHost::Part {
        document,
        bytes: Bytes::new(bytes).expect("it is short"),
        last: true,
    }
}

/// A message that no page asked for.
fn made(last: u32, how: u64) -> ToHost {
    let mut chance = Chance(how);
    let request = Request(other(last, chance.next()));
    let document = Document(chance.one(&[1, 1, 1, 2, 3]));
    let piece = Bytes::new(*b"abc").expect("short");
    let says = [
        Says::Drops,
        Says::Read { bytes: 1 },
        Says::Read { bytes: 0 },
        Says::Closes {
            code: Some(1000),
            reason: Str::new("").expect("short"),
        },
        Says::Closes {
            code: Some(70_000),
            reason: Str::new("a").expect("short"),
        },
        Says::Piece {
            is_text: true,
            bytes: piece.clone(),
            last: false,
        },
        Says::Piece {
            is_text: false,
            bytes: piece,
            last: true,
        },
    ];
    let waits = [
        Waits::Nothing,
        Waits::Answers,
        Waits::Paths,
        Waits::Time { at: 0 },
        Waits::Time { at: u32::MAX },
        Waits::Memory,
    ];
    match chance.below(17) {
        15 => {
            let window = Navigable(chance.one(&[0, 1, 2, 9, Navigable::OTHERS, u32::MAX]));
            let around = Navigable(chance.one(&[0, 1, 2, Navigable::OTHERS]));
            let name = Str::new("a").expect("short");
            let place = chance.one(&[0, 1, u32::MAX]);
            let change = match chance.below(6) {
                3 => windows::Change::Opens {
                    window,
                    opener: Some(around),
                    name,
                    popup: chance.one(&[None, Some(Window::COMMON.whole)]),
                },
                4 => windows::Change::Opener {
                    window,
                    opener: (place == 0).then_some(around),
                },
                0 => windows::Change::Enters {
                    window,
                    around,
                    place,
                    name,
                    entered: chance.one(&[
                        windows::Entered::Script,
                        windows::Entered::Asks,
                        windows::Entered::Rests,
                    ]),
                },
                1 => windows::Change::Named { window, name },
                5 => windows::Change::Local { window },
                _ => windows::Change::Leaves { window },
            };
            long(document, Did::Windows { change })
        }
        16 => {
            let window = |chance: &mut Chance| {
                Navigable(chance.one(&[0, 1, 2, Navigable::OTHERS, Navigable::OTHERS + 1]))
            };
            let port = |chance: &mut Chance| Port(chance.one(&[0, 1, 2, 1 << 31, (1 << 31) + 1]));
            let ports = (0..chance.below(3)).map(|_| Goes {
                port: port(&mut chance),
                is_new: chance.below(2) == 0,
                heard: chance.one(&[0, 1, u32::MAX]),
            });
            let ports = List::new(ports.collect()).expect("short");
            let to = match chance.below(6) {
                3 => To::Worker {
                    from: window(&mut chance),
                    worker: chance.one(&[0, 1, 2, 3, u32::MAX]),
                },
                4 => To::Client {
                    client: Str::new(chance.one(&["", "a"])).expect("short"),
                },
                5 => To::Channel {
                    from: window(&mut chance),
                    name: Str::new(chance.one(&["", "one"])).expect("short"),
                },
                0 => To::Port {
                    port: port(&mut chance),
                },
                1 => {
                    let port = port(&mut chance);
                    let does = match chance.below(3) {
                        0 => Does::Starts { port },
                        1 => Does::Closes { port },
                        _ => Does::Heard { port, count: 1 },
                    };
                    return long(document, Did::Ports { does });
                }
                _ => To::Window {
                    from: window(&mut chance),
                    to: window(&mut chance),
                    target: Str::new(chance.one(&["*", "null", "", "http://far.test"]))
                        .expect("short"),
                },
            };
            let post = Post {
                to,
                ports,
                value: Bytes::new(*b"abc").expect("short"),
                came: chance.one(&[0, 1, u32::MAX]),
            };
            long(document, Did::Posts { post })
        }
        14 => ToHost::FrameSized {
            document,
            request,
            size: Size {
                width: chance.one(&[0, 300, u32::MAX]),
                height: 150,
            },
            zoom: Zoom::near(chance.one(&[0.0, 1.0, 1.25, 1e9])),
            owner: Owner {
                is_dark: true,
                asks_dark: chance.one(&[false, true]),
                has_bars: chance.one(&[false, true]),
                margin_width: chance.one(&[None, Some(u32::MAX)]),
                margin_height: None,
            },
        },
        10.. => {
            let at = chance.one(&[0, 0, 100, u32::MAX]);
            let did = did(&mut chance);
            long_at(document, at, did)
        }
        0..=2 => ToHost::Cancel { request },
        3 => ToHost::FrameGone { document, request },
        4 => ToHost::Taken {
            request,
            bytes: chance.one(&[0, 1, 3, u32::MAX]),
        },
        5..=7 => ToHost::Socket {
            request,
            says: chance.one(&says),
        },
        8 => ToHost::AskFont {
            file: File(chance.below(3) as u32),
        },
        _ => ToHost::Resting {
            document,
            waits: chance.one(&waits),
            at: chance.one(&[0, 1, u32::MAX]),
            inputs: chance.below(2) as u32,
            is_awaited: false,
            memory: chance.one(&[0, u64::MAX]),
            done: chance.one(&[0, u64::MAX]),
            heard: chance.one(&[0, u64::MAX]),
            woken: chance.one(&[0, u64::MAX]),
            again: chance.one(&[0, u64::MAX]),
            visit: VisitIs::Goes,
        },
    }
}

impl Mouth {
    /// What is said in place of this message.
    fn says(&mut self, message: &ToHost) -> Vec<ToHost> {
        if let ToHost::Ask {
            document,
            request,
            address,
            ..
        } = message
        {
            self.last = request.0;
            if address.ends_with(OF_SCRIPT) {
                self.ran = Some(*document);
            }
            let written = address.split_once("/changes/");
            if let (None, Some((_, written))) = (&self.changes, written) {
                self.changes = Some(Changes::read(written));
                return vec![message.clone()];
            }
        }
        let Some(Changes(changes)) = &self.changes else {
            return vec![message.clone()];
        };
        let its: Vec<_> = changes
            .iter()
            .filter(|of| of.0 == self.count)
            .copied()
            .collect();
        self.count += 1;
        let mut says = vec![message.clone()];
        if self.ran.is_some() && !its.is_empty() {
            self.places.push(place(message));
        }
        for (_, change, how) in its {
            match change {
                Drops => says.clear(),
                Twice => says.extend(says.clone()),
                Later => {
                    let count = how as usize % 12;
                    self.held.extend(says.drain(..).map(|of| (Some(count), of)));
                }
                Behind => self.held.extend(says.drain(..).map(|of| (None, of))),
                Number => says = says.into_iter().map(|of| with_number(of, how)).collect(),
                OfDocument => says = says.into_iter().map(|of| with_document(of, how)).collect(),
                Byte => says = says.into_iter().map(|of| with_byte(of, how)).collect(),
                Adds => says.insert(0, made(self.last, how)),
                Ends => std::process::exit(0),
            }
        }
        let is_rest = matches!(message, ToHost::Resting { .. });
        for (left, of) in std::mem::take(&mut self.held) {
            match left {
                Some(0) => says.push(of),
                Some(left) => self.held.push((Some(left - 1), of)),
                None if is_rest => says.push(of),
                None => self.held.push((None, of)),
            }
        }
        let is_more = matches!(
            message,
            ToHost::AskGuard { .. } | ToHost::AskHeader { .. } | ToHost::AskBytes { .. }
        );
        if let (Some(document), false) = (self.ran, is_more || self.is_under_way) {
            let gap = |of: String| ToHost::Gap {
                document,
                what: Str::cut(&format!("{CHANGED}{of}")),
                of: Str::cut(""),
                on: On::Visit,
            };
            says.splice(0..0, self.places.drain(..).map(gap));
        }
        self.is_under_way = matches!(message, ToHost::Part { last: false, .. });
        says
    }
}

/// How the renderer in this process says something.
fn say(message: &ToHost, mut zone: &Channel) -> std::io::Result<()> {
    let mut mouth = MOUTH.lock().expect("nothing fails while it speaks");
    let all = mouth.says(message);
    let bytes: Vec<u8> = all.iter().flat_map(frame).collect();
    zone.write_all(&bytes)
}

/// A page has its parts, in one of two orders, behind the style sheet that says the changes, which is the first thing it asks for. Its script waits for
/// each style sheet and script before it: for all of the parts behind them, and for that one alone before them.
const HEAD: &str = r#"<!doctype html><title>a</title>
<link rel=stylesheet href="/changes/CHANGES">
"#;

const PARTS: &str = r#"<link rel=stylesheet href="/style.css"><link rel=icon href="/icon">
<style>@font-face { font-family: a; src: url(/font) } p { font-family: a, serif }</style>
<p>text<img src="/image"><img src="http://far.test:PORT/image">
<iframe src="/frame"></iframe><iframe src="http://far.test:PORT/frame"></iframe><iframe srcdoc="<script src=/script.js></script>"></iframe>
<iframe sandbox="allow-scripts" srcdoc="<script src=/script.js></script><iframe src=/frame></iframe>"></iframe><iframe src="data:text/html,<p>a"></iframe>
<script src="/script.js"></script><script type=module src="/module.js"></script><audio src="/audio"></audio>
"#;

const SCRIPT: &str = r#"<script>
document.cookie = "a=b"; localStorage.a = "b"; sessionStorage.a = "b"; history.pushState(1, "", "/?pushed");
const all = [], url = (path, far) => (far ? "http://far.test:PORT" : "") + path;
const does = (name, of) => all.push(of().catch(() => {}));
for (const far of [false, true]) {
  does("text", async () => (await fetch(url("/slow", far))).text());
  does("posts", async () => (await fetch(url("/text", far), { method: "POST", body: "a", headers: { "x-a": "b" } })).json());
  for (const redirect of ["follow", "manual", "error"]) does(redirect, () => fetch(url("/moves", far), { redirect }));
  does("aborted", async () => { const of = new AbortController(); const got = fetch(url("/slow", far), { signal: of.signal }); of.abort(); await got; });
}
does("reads", async () => { const reader = (await fetch("/slow")).body.getReader(); await reader.read(); await reader.cancel(); });
does("aborted late", async () => { const of = new AbortController(); const got = await fetch("/slow", { signal: of.signal }); of.abort(); await got.text(); });
does("xhr", () => new Promise((done) => { const x = new XMLHttpRequest(); x.open("GET", "/slow"); x.onloadend = done; x.send(); }));
does("events", () => new Promise((done) => { const of = new EventSource("/events"); of.onmessage = () => { of.close(); done(); }; }));
for (const ends of [true, false]) does("socket", () => new Promise((done) => {
  const of = new WebSocket("ws://localhost:PORT/socket");
  of.onopen = () => { of.send("abc"); of.send(new Uint8Array(3)); };
  of.onmessage = () => ends && of.close(1000, "a"); of.onclose = done; of.onerror = done;
}));
for (const type of ["classic", "module"]) does("worker", () => new Promise((done) => {
  const of = new Worker("/worker.js", { type }); of.onmessage = () => { of.terminate(); done(); }; of.onerror = done;
}));
does("frame", async () => { const of = document.createElement("iframe"); of.src = "http://far.test:PORT/slow"; document.body.append(of); of.remove(); });
does("frames speak", async () => { addEventListener("message", (e) => { if (e.source && e.data === 1) e.source.postMessage(2, "*"); });
  const of = document.createElement("iframe"); of.sandbox = "allow-scripts"; of.name = "speaks";
  of.srcdoc = "<iframe></iframe><script>name = 'a'; parent.postMessage(1, '*'); onmessage = (e) => parent.postMessage(new Uint8Array(3), e.origin); document.querySelector('iframe').remove()</scr" + "ipt>";
  document.body.append(of); });
does("service worker", async () => {
  const own = navigator.serviceWorker, heard = new Promise((done) => { own.onmessage = done; }), r = await own.register("/service.js", { scope: "/" });
  await own.ready; r.active.postMessage(new Uint8Array(3)); new BroadcastChannel("one").postMessage(1); await heard;
  for (const path of ["/text?made", "/text?far", "/slow?kept"]) await (await fetch(path)).text().catch(() => 0);
  await r.update(); await r.unregister(); });
does("frame moves", async () => { const of = document.querySelector("iframe"); of.src = "http://far.test:PORT/frame"; of.src = "/frame"; });
Promise.all(all).then(() => { NEXT });
</script>"#;

/// What the server says to a page of these changes.
fn server(changes: &str, asked: &Asked) -> Sends {
    let host = asked.headers.iter().find(|(name, _)| name == "host");
    let port = host.and_then(|(_, host)| host.rsplit(':').next());
    let port = port.expect("a port of its own is in the field");
    let of = |fields: &str, body: &str| {
        Sends {
        bytes: format!(
            "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: x-a\r\n{fields}Content-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .into(),
        closes: false,
    }
    };
    let page = |parts: [&str; 2], next: &str| {
        let page = [HEAD, "<body>", parts[0], parts[1]].concat();
        let page = page.replace("PORT", port).replace("CHANGES", changes);
        of("Content-Type: text/html\r\n", &page.replace("NEXT", next))
    };
    let is_plain = |kind: &str, body: &str| of(&format!("Content-Type: {kind}\r\n"), body);
    if asked.method == "OPTIONS" {
        return of("", "");
    }
    match &asked.path[..] {
        "/" => page([PARTS, SCRIPT], r#"fetch("/over")"#),
        "/leaves" => page([PARTS, SCRIPT], r#"location.href = "/""#),
        "/early" => page([SCRIPT, PARTS], r#"fetch("/over")"#),
        "/leaves/early" => page([SCRIPT, PARTS], r#"location.href = "/early""#),
        "/script.js" => is_plain("text/javascript", "self.ran = true;"),
        "/module.js" => is_plain("text/javascript", r#"import "/dependency.js"; import("/dependency.js?later");"#),
        "/dependency.js" | "/dependency.js?later" => is_plain("text/javascript", "export default 1;"),
        "/worker.js" => is_plain(
            "text/javascript",
            r#"const open = indexedDB.open("d", 1); open.onupgradeneeded = () => open.result.createObjectStore("s").createIndex("i", "a"); open.onsuccess = () => open.result.transaction("s", "readwrite").objectStore("s").put({ a: 1 }, [2, "b"]); navigator.locks.request("l", () => new Promise(() => 0)); fetch("/slow").catch(() => 0); fetch("/text").then((of) => of.text()).then(postMessage); new Worker("/script.js");"#,
        ),
        "/service.js" => is_plain(
            "text/javascript",
            r#"importScripts("/script.js"); oninstall = (e) => { skipWaiting(); e.waitUntil(caches.open("a").then((of) => of.add("/text"))); }; onactivate = (e) => e.waitUntil(clients.claim());
            const one = new BroadcastChannel("one"); one.onmessage = () => one.postMessage(2);
            onmessage = (e) => { e.source.postMessage(1); e.waitUntil(clients.matchAll({ includeUncontrolled: true, type: "all" }).then((all) => all.forEach((of) => of.postMessage(of.url)))); };
            onfetch = (e) => { const url = e.request.url; if (url.endsWith("made")) e.respondWith(new Response(new Blob(["a"]).stream()));
              if (url.endsWith("far")) e.respondWith(fetch(e.request)); if (url.endsWith("kept")) e.respondWith(caches.match("/text")); };"#,
        ),
        "/style.css" => is_plain("text/css", r#"@import "/more.css"; p { background: url(/image?style) }"#),
        "/frame" => is_plain("text/html", r#"<script>document.cookie = "c=d"; history.replaceState(1, "", "/frame?b"); const open = indexedDB.open("d", 1); open.onupgradeneeded = () => open.result.createObjectStore("s").createIndex("i", "a"); open.onsuccess = () => open.result.transaction("s", "readwrite").objectStore("s").put({ a: 1 }, [2, "b"]); navigator.locks.request("l", { steal: true }, () => navigator.locks.query()); fetch("/text")</script>"#),
        "/image" => is_plain("image/svg+xml", r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"/>"#),
        "/events" => is_plain("text/event-stream", "data: a\n\n"),
        "/moves" => Sends {
            bytes: b"HTTP/1.1 302 Found\r\nAccess-Control-Allow-Origin: *\r\nLocation: /text\r\nContent-Length: 0\r\n\r\n".to_vec(),
            closes: false,
        },
        "/slow" => {
            let mut sends = of("Content-Type: text/x-a\r\n", &"a".repeat(70_000));
            // The rest of it never comes.
            sends.bytes.truncate(69_000);
            sends.closes = true;
            sends
        }
        "/socket" => {
            let key = asked.headers.iter().find(|(name, _)| name == "sec-websocket-key");
            let accept = compute_sec_websocket_accept(&key.expect("a handshake has one").1);
            let head = format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n");
            Sends {
                bytes: [head.as_bytes(), b"\x81\x03abc"].concat(),
                closes: true,
            }
        }
        _ => is_plain("text/plain", "1"),
    }
}

/// How far a page came.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Came {
    /// No script of its own ran.
    Nowhere,
    ToItsScript,
    ToItsEnd,
}

/// The place that a line of the host names as changed.
fn changed(line: &str) -> Option<&str> {
    let (_, of) = line.split_once("@GAP ")?.1.split_once(CHANGED)?;
    of.split('"').next()
}

/// Runs a host at a page of these changes, of which the seed says the kind. Why the host ended, where it is not well.
fn run(
    programs: &Programs,
    name: &str,
    changes: &Changes,
    seed: u64,
    places: &Mutex<BTreeMap<String, usize>>,
) -> Result<Came, String> {
    let written = changes.written();
    let answers: Server = Arc::new(move |asked: &Asked| server(&written, asked));
    let path = match (seed.is_multiple_of(7), seed / 2 % 2 == 0) {
        (false, true) => "/",
        (true, true) => "/leaves",
        (false, false) => "/early",
        (true, false) => "/leaves/early",
    };
    let has = Has {
        solver: !seed.is_multiple_of(3),
        window: seed.is_multiple_of(5),
        by_hand: false,
    };
    let mut host = Host::start(programs, name, answers, path, has);
    let is_shown = said("--changes").is_some();
    let mut came = Came::Nowhere;
    let began = Instant::now();
    loop {
        let next = host.next(REST).filter(|_| began.elapsed() < MOST);
        if let (true, Some(seen)) = (is_shown, &next) {
            println!("{seen:?}");
        }
        match next {
            Some(Seen::Ended(status)) => return host.is_well(status).map(|()| came),
            Some(Seen::Asked(path)) if path == "/over" => {
                return host.stop().map(|()| Came::ToItsEnd);
            }
            None => return host.stop().map(|()| came),
            // No markup names this address.
            Some(Seen::Asked(path)) if path == OF_SCRIPT => came = Came::ToItsScript,
            Some(Seen::Said(line)) => {
                if let Some(place) = changed(&line) {
                    let mut places = places.lock().expect("nothing fails while it is counted");
                    *places.entry(place.to_owned()).or_default() += 1;
                }
            }
            Some(_) => {}
        }
    }
}

/// The fewest of these changes that still end the host, and how it says that.
fn fewest(programs: &Programs, mut changes: Changes, seed: u64, mut why: String) -> String {
    let mut at = 0;
    while at < changes.0.len() && changes.0.len() > 1 {
        let mut less = changes.clone();
        less.0.remove(at);
        // What comes from the server comes at another moment each time.
        let again = (0..4).find_map(|time| {
            run(
                programs,
                &format!("{seed}-{at}-{time}"),
                &less,
                seed,
                &Mutex::default(),
            )
            .err()
        });
        match again {
            Some(still) => (changes, why) = (less, still),
            None => at += 1,
        }
    }
    format!(
        "--seed {seed} --changes {}: {changes:?}: {why}",
        changes.written()
    )
}

/// What stands behind this word on the command line.
fn said(word: &str) -> Option<String> {
    std::env::args().skip_while(|of| of != word).nth(1)
}

fn main() {
    if is_renderer() {
        apiclient_renderer_process::run(say, None);
    }
    let programs = Programs::new(env!("CARGO_BIN_EXE_apiclient-renderer-process"));
    let number = |word| said(word).map(|of| of.parse::<u64>().expect("a number stands behind it"));
    let from = number("--seed").unwrap_or(1);
    let given = said("--changes").map(|of| Changes::read(&of));
    let seconds = number("--seconds").map(Duration::from_secs);
    let began = Instant::now();
    let (mut next, mut failed) = (from, Vec::new());
    let is_over = |next: u64| match seconds {
        Some(seconds) => began.elapsed() >= seconds,
        None => next >= from + RUNS || given.is_some() && next > from,
    };
    // A host over renderers that all end at once is as well as any. A slow machine may leave a page no time, once.
    let none = Changes(Vec::new());
    let comes = |seed: u64| {
        let once = |time| {
            let name = format!("none-{seed}-{time}");
            run(&programs, &name, &none, seed, &Mutex::default()) == Ok(Came::ToItsEnd)
        };
        (0..5).any(once)
    };
    assert!(
        comes(1) && comes(2),
        "no renderer that says what it means came to the end of one of the two pages, so little would be tested"
    );
    let places = Mutex::default();
    let (scripts, ends) = (AtomicUsize::new(0), AtomicUsize::new(0));
    while !is_over(next) {
        let seeds: Vec<u64> = (next..next + if given.is_some() { 1 } else { 20 }).collect();
        next += seeds.len() as u64;
        failed.extend(all(3, &seeds, |seed| {
            let changes = given.clone().unwrap_or_else(|| Changes::of(*seed));
            let result = run(&programs, &seed.to_string(), &changes, *seed, &places);
            let came = result.map_err(|why| fewest(&programs, changes, *seed, why))?;
            scripts.fetch_add(usize::from(came != Came::Nowhere), Ordering::Relaxed);
            ends.fetch_add(usize::from(came == Came::ToItsEnd), Ordering::Relaxed);
            Ok(())
        }));
    }
    failed.iter().for_each(|why| println!("FAIL {why}"));
    println!(
        "{} runs from the seed {from} on, {} failed, and the script of {} pages ran, of {} to its end",
        next - from,
        failed.len(),
        scripts.into_inner(),
        ends.into_inner()
    );
    let places = places
        .into_inner()
        .expect("nothing failed while it was counted");
    println!(
        "{} messages of {} kinds were changed after a script ran: {places:?}",
        places.values().sum::<usize>(),
        places.len()
    );
    drop(programs);
    assert!(
        failed.is_empty(),
        "each failure above says what is not well"
    );
}
