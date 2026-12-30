//! What the documents of this renderer ask of the zone, and its answers as they come.

use crate::caches;
use crate::databases;
use crate::images::Files;
use crate::locks;
use crate::service_workers;
use crate::sockets::Socket;
use crate::visit::{routed, timing};
use apiclient_messages::caches::Done;
use apiclient_messages::databases::Done as DatabaseDone;
use apiclient_messages::locks::Done as LockDone;
use apiclient_messages::own::{Own as ToZone, Weighs as Weighed};
use apiclient_messages::service_workers::{Done as Serves, Registration};
use apiclient_messages::streams::{Comes as Told, Ends as Ended, Wants as How};
use apiclient_messages::visit::{Owner, Size, Zoom};
use apiclient_messages::windows::Navigable;
use apiclient_messages::{
    AddressSpace, Bytes, Cache, Client, Credentials, Destination, Document, End, Filter, FrameOf,
    Mode, Policy, Redirect, Request, Str, ToHost, ToRenderer, Way,
};
use renderer_page::ImageFile;
use renderer_solver::caches::Does;
use renderer_solver::service_workers::Registration as Known;
use renderer_solver::{
    Answer, Ask, Came, Client as From, Comes, Destination as For, Ends, Filter as Seen, Heard,
    Load, Own, Reply, Says, Sent, Sizes, Wants, Weighs, fragment_of,
};
use std::collections::HashMap;
use std::sync::Arc;

/// Of which module of `apiclient_messages` a `Done` is.
#[derive(Clone, Copy)]
enum Of {
    Caches,
    Workers,
    Databases,
    Locks,
    Weighs,
}

/// A request that has no answer yet.
struct Open {
    /// The page that asked, and not its frame.
    document: Document,
    /// The document that asked, that or one of a frame.
    asker: Document,
    /// Its number in the page's solver.
    number: u32,
    /// The fragment of the address, of an image.
    image: Option<String>,
    is_frames: bool,
    is_media: bool,
    /// Which `Done` its answer is, if one.
    done: Option<Of>,
    /// The answer as far as it came, and what `Violates` said of it.
    reply: Reply,
    /// Its body as far as it came.
    body: Vec<u8>,
    violates: Vec<u32>,
    /// What `FrameIs` said.
    referrer: Option<String>,
    /// The bytes of `Served` as far as they came, and what they said.
    served: Vec<u8>,
    registration: Option<Known>,
}

pub struct Requests {
    last: u32,
    open: HashMap<Request, Open>,
    /// Those that their page gave up, of which the zone may have said more before it heard that.
    cancelled: HashMap<Request, Document>,
    /// Which each request of a document's solver became, by its number there. They stay, since a later record may name one.
    numbers: HashMap<(Document, u32), Request>,
    /// The number that the zone gave the document of a frame, by the page and what the solver calls it (`Sent::document`).
    frames: HashMap<(Document, u32), Document>,
    /// Those whose documents are in other renderers, and of these the documents that asked, until no frame shows them.
    far: HashMap<Request, Far>,
    askers: HashMap<Request, Document>,
    sockets: HashMap<Request, Socket>,
    files: Arc<Files>,
}

/// What a request comes to, or the next of what it does, so many milliseconds behind the asking.
pub enum News {
    Came(Came),
    Heard(Comes, f64),
    /// What the page may know of how it came, before the last of it, or its head: see `Explorer::loaded`.
    Loaded(Load),
    /// The end of what was heard, and how long its body was before its codings.
    Ends(Ends, f64, u64),
}

/// What is known of a document in another renderer.
#[derive(Clone, Copy)]
enum Far {
    /// It is not loaded. Who waits for it, a page and its number there.
    Loads(Option<(Document, u32)>),
    /// It was, behind so many milliseconds.
    Is(u32),
}

/// What a request comes to at once.
pub enum Asks {
    /// These messages ask for it.
    Zone(Vec<ToHost>),
    /// It is a wait for a document of another renderer, of which a message will come.
    Waits,
    Came(Came),
    /// No message holds it, so it does not leave.
    Unsaid,
}

impl Requests {
    pub fn files(&self) -> &Files {
        &self.files
    }

    pub fn new(files: Arc<Files>) -> Requests {
        Requests {
            last: 0,
            open: HashMap::new(),
            cancelled: HashMap::new(),
            numbers: HashMap::new(),
            frames: HashMap::new(),
            far: HashMap::new(),
            askers: HashMap::new(),
            sockets: HashMap::new(),
            files,
        }
    }

    /// `is_visits`: whether the page's renderer runs the visit alone.
    pub fn ask(&mut self, page: Document, is_visits: bool, ask: &Ask) -> Asks {
        if let Some(number) = ask.sent.loads.checked_sub(1) {
            let request = self.number(page, number);
            let request = request.expect("a document that was asked for");
            let far = self.far.get_mut(&request);
            return match far.expect("a document that is in another renderer") {
                Far::Is(took) => Asks::Came(is_loaded(*took)),
                far => {
                    *far = Far::Loads(Some((page, ask.number)));
                    Asks::Waits
                }
            };
        }
        let request = Request(self.last + 1);
        let by = ask.sent.by.map(|number| {
            let by = self.number(page, number);
            by.expect("a sheet or a script was asked for ahead of what it names")
        });
        let document = self.document(page, ask.sent.document);
        let own = ask.sent.own.as_ref().map(|own| match own {
            Own::Caches(does) => {
                let does = caches::does(does, |of| self.number(page, of - 1));
                does.map(|does| ToZone::Caches { does })
            }
            Own::Workers(does) => service_workers::does(does).map(|does| ToZone::Workers { does }),
            Own::Databases(does) => databases::does(does).map(|does| ToZone::Databases { does }),
            Own::Locks(does) => locks::does(does).map(|does| ToZone::Locks { does }),
            Own::Weighs => Some(ToZone::Weighs),
        });
        let ahead = ask.sent.ahead_of.map(service_workers::goes_ahead);
        let own = own.or(ahead.map(|does| Some(ToZone::Workers { does })));
        let body = match own {
            Some(None) => return Asks::Unsaid,
            Some(Some(own)) => Some(own.bytes()),
            None => ask.sent.body.clone(),
        };
        let Some(messages) = asking(document, (request, by), ask, body.as_deref()) else {
            return Asks::Unsaid;
        };
        self.last += 1;
        let is_image = ask.sent.destination.is_image();
        let image = is_image.then(|| fragment_of(&ask.sent.address).to_owned());
        let open = Open {
            document: page,
            asker: document,
            number: ask.number,
            image,
            is_frames: matches!(ask.sent.destination, For::Frame | For::Document),
            is_media: matches!(ask.sent.destination, For::Audio | For::Video),
            done: match &ask.sent.own {
                // The bytes of a body.
                None | Some(Own::Caches(Does::Reads(_))) => None,
                Some(Own::Caches(_)) => Some(Of::Caches),
                Some(Own::Workers(_)) => Some(Of::Workers),
                Some(Own::Databases(_)) => Some(Of::Databases),
                Some(Own::Locks(_)) => Some(Of::Locks),
                Some(Own::Weighs) => Some(Of::Weighs),
            },
            served: Vec::new(),
            registration: None,
            reply: Reply::default(),
            body: Vec::new(),
            violates: Vec::new(),
            referrer: None,
        };
        self.open.insert(request, open);
        if ask.sent.destination == For::Socket {
            let socket = Socket::new(request, page, is_visits, ask);
            self.sockets.insert(request, socket);
        }
        self.numbers.insert((page, ask.number), request);
        Asks::Zone(messages)
    }

    /// The zone has a document of this number stand beside the first of a page. What the solver of that calls it: no document of a frame has a
    /// number of a request that is so great.
    pub fn joins(&mut self, page: Document, document: Document) -> u32 {
        let number = (1 << 31) | document.0;
        self.frames.insert((page, number), document);
        number
    }

    /// The zone's number of a document, by what the solver of its page calls it.
    pub fn document(&self, page: Document, number: u32) -> Document {
        match number {
            0 => page,
            number => {
                let found = self.frames.get(&(page, number));
                *found.expect("the zone gave it one")
            }
        }
    }

    /// The message that no frame of the visit shows any more what a request led to in another renderer. None for one that did not leave,
    /// whose document is in none.
    pub fn gone(&mut self, page: Document, number: u32) -> Option<ToHost> {
        let request = self.number(page, number - 1)?;
        let document = self.askers.remove(&request)?;
        Some(ToHost::FrameGone { document, request })
    }

    /// The message that the frame which shows it has a content box of this size.
    pub fn sized(
        &self,
        page: Document,
        number: u32,
        (size, zoom, owner): (Size, Zoom, Owner),
    ) -> Option<ToHost> {
        let request = self.number(page, number - 1)?;
        let document = *self.askers.get(&request)?;
        Some(ToHost::FrameSized {
            document,
            request,
            size,
            zoom,
            owner,
        })
    }

    /// The zone's number of a request, or none for one that was never asked for.
    pub fn number(&self, document: Document, number: u32) -> Option<Request> {
        self.numbers.get(&(document, number)).copied()
    }

    /// The page read so many more bytes of the answer to a request.
    pub fn takes(&self, page: Document, number: u32, bytes: u32, say: &dyn Fn(&ToHost)) {
        let request = self.number(page, number).expect("a request with an answer");
        if self.open.contains_key(&request) {
            say(&ToHost::Taken { request, bytes });
        }
    }

    /// The page does this at this moment with the request that its solver calls by this number: what of it the solver hears, if anything.
    pub fn does(
        &mut self,
        page: Document,
        (at, number): (f64, u32),
        (says, bytes): (Says, Vec<u8>),
        say: &dyn Fn(&ToHost),
    ) -> Option<(Comes, f64)> {
        // None for one that no message holds.
        let request = self.number(page, number)?;
        let Some(socket) = self.sockets.get_mut(&request) else {
            debug_assert_eq!(says, Says::Drops, "a page speaks on a socket alone");
            if let Some(open) = self.open.remove(&request) {
                self.cancelled.insert(request, open.asker);
                say(&ToHost::Cancel { request });
            } else if let Some(document) = self.askers.remove(&request) {
                // Its document is in another renderer, and no frame came to show it.
                say(&ToHost::FrameGone { document, request });
            }
            return None;
        };
        let (messages, heard, took) = socket.does(at, says, bytes);
        messages.iter().for_each(say);
        Some((Comes::Socket(heard?), took))
    }

    /// Takes a message about a request. With its last one, or with what came of a socket: whose it was, its number there, and what came of
    /// it. `say`: tells the zone.
    pub fn hear(
        &mut self,
        message: ToRenderer,
        say: &dyn Fn(&ToHost),
    ) -> Option<(Document, u32, News)> {
        if let Some((request, is_last)) = names(&message)
            && let Some(document) = self.cancelled.get(&request).copied()
        {
            // The answer crossed the word that nobody wants it. Where it is a document in another renderer, that hears it once more.
            if let ToRenderer::Ended {
                end: End::Elsewhere,
                ..
            } = message
            {
                say(&ToHost::FrameGone { document, request });
            }
            if is_last {
                self.cancelled.remove(&request);
            }
            return None;
        }
        if let ToRenderer::Stream {
            request,
            took,
            comes,
        } = message
        {
            let open = self.open.get_mut(&request).expect("it was asked for");
            let (document, number) = (open.document, open.number);
            let comes = match comes {
                Told::Head => {
                    let violates = std::mem::take(&mut open.violates);
                    let reply = std::mem::take(&mut open.reply);
                    Comes::Head(Reply { violates, ..reply })
                }
                Told::Bytes { bytes } => Comes::Bytes(bytes.to_vec()),
                Told::Ends { .. } if !open.violates.is_empty() => {
                    let violates = std::mem::take(&mut open.violates);
                    self.open.remove(&request);
                    Comes::Forbidden(violates)
                }
                Told::Ends { how, length } => {
                    self.open.remove(&request);
                    let how = match how {
                        Ended::Whole => Ends::Whole,
                        Ended::Failed => Ends::Failed,
                        Ended::Refused => Ends::Refused,
                    };
                    return Some((document, number, News::Ends(how, took.into(), length)));
                }
            };
            return Some((document, number, News::Heard(comes, took.into())));
        }
        if let ToRenderer::Loaded { request, load } = message {
            let open = self
                .open
                .get(&request)
                .expect("it has its answer behind this");
            let load = Load {
                timing: load.timing.as_ref().map(timing),
                worker: f64::from(load.worker) / 10.0,
                routed: routed(&load.routed),
                kind: load.kind.to_string(),
                status: load.status,
                sizes: Sizes {
                    encoded: load.length,
                    decoded: open.body.len() as u64,
                },
            };
            return Some((open.document, open.number, News::Loaded(load)));
        }
        if let ToRenderer::Socket {
            request,
            took,
            hears,
        } = message
        {
            self.open.remove(&request);
            let socket = self.sockets.get_mut(&request).expect("it was asked for");
            let (messages, heard) = socket.hears(hears);
            messages.iter().for_each(say);
            let news = News::Heard(Comes::Socket(heard?), took.into());
            return Some((socket.page, socket.number, news));
        }
        if let ToRenderer::Ended {
            request,
            end: End::Failed,
            took,
        } = message
            && self.sockets.contains_key(&request)
        {
            let open = self
                .open
                .remove(&request)
                .expect("a socket that is asked for");
            return Some((
                open.document,
                open.number,
                News::Heard(Comes::Socket(Heard::Failed), took.into()),
            ));
        }
        let (document, number, came) = self.answered(message)?;
        Some((document, number, News::Came(came)))
    }

    fn answered(&mut self, message: ToRenderer) -> Option<(Document, u32, Came)> {
        const OPEN: &str = "the zone answers what was asked and has no answer";
        match message {
            ToRenderer::Answered {
                request,
                address,
                redirected,
                filter,
                status,
                status_text,
                ..
            } => {
                let open = self.open.get_mut(&request).expect(OPEN);
                debug_assert!(open.body.is_empty(), "a request is answered once");
                open.reply = Reply {
                    url: address.to_string(),
                    status: u16::try_from(status).expect("a status has three digits"),
                    status_text: units(&status_text),
                    redirected,
                    kind: match filter {
                        Filter::Basic => Seen::Basic,
                        Filter::Cors => Seen::Cors,
                        Filter::Opaque => Seen::Opaque,
                        Filter::OpaqueRedirect => Seen::OpaqueRedirect,
                    },
                    // `FrameIs` came before.
                    is_apart: open.reply.is_apart,
                    ..Reply::default()
                };
                None
            }
            ToRenderer::AnswerHeader {
                request,
                name,
                value,
            } => {
                let reply = &mut self.open.get_mut(&request).expect(OPEN).reply;
                reply.headers.push((name.to_string(), units(&value)));
                None
            }
            ToRenderer::Violates { request, guard } => {
                let open = self.open.get_mut(&request).expect(OPEN);
                open.violates.push(guard);
                None
            }
            ToRenderer::AnswerBytes { request, bytes } => {
                let open = self.open.get_mut(&request).expect(OPEN);
                open.body.extend_from_slice(&bytes);
                None
            }
            ToRenderer::FrameIs {
                request,
                document,
                referrer,
                is_apart,
            } => {
                let open = self.open.get_mut(&request).expect(OPEN);
                open.referrer = Some(referrer.to_string());
                open.reply.is_apart = is_apart;
                let number = (open.document, open.number + 1);
                self.frames.insert(number, document);
                None
            }
            ToRenderer::Served {
                request,
                bytes,
                last,
            } => {
                let open = self.open.get_mut(&request).expect(OPEN);
                open.served.extend_from_slice(&bytes);
                if last {
                    let of = Registration::of(&std::mem::take(&mut open.served));
                    let of = of.expect("the zone says which registration it is");
                    open.registration = Some(service_workers::registration(&of));
                }
                None
            }
            ToRenderer::FrameLoaded { request, took } => {
                // None for a document that no frame came to show: the page gave it up meanwhile.
                let was = self.far.get_mut(&request)?;
                match std::mem::replace(was, Far::Is(took)) {
                    Far::Loads(waits) => {
                        waits.map(|(document, number)| (document, number, is_loaded(took)))
                    }
                    Far::Is(_) => panic!("{request:?} was loaded before"),
                }
            }
            ToRenderer::Ended { request, end, took } => {
                let open = self.open.remove(&request).expect(OPEN);
                let answer = match end {
                    End::Elsewhere => {
                        self.far.insert(request, Far::Loads(None));
                        self.askers.insert(request, open.asker);
                        Answer::Elsewhere
                    }
                    // Which document the frame would have is not known, but that it has one is.
                    End::Unsent if open.is_frames => {
                        self.far.insert(request, Far::Is(0));
                        Answer::Elsewhere
                    }
                    End::Unsent => return Some((open.document, open.number, Came::Unsent)),
                    End::Failed if !open.violates.is_empty() => Answer::Forbidden(open.violates),
                    End::Failed => Answer::Failed,
                    End::Whole if let Some(fragment) = &open.image => {
                        let drawn = open.reply.is_drawing().then_some(&**fragment);
                        let is_alone = open.reply.is_alone();
                        let file = self.files.read(open.body, drawn);
                        file.map_or(Answer::Failed, |file| {
                            Answer::Image(ImageFile { is_alone, ..file })
                        })
                    }
                    End::Whole if open.is_media => played(open.reply.status, &open.body),
                    End::Whole if let Some(of) = open.done => {
                        let (body, is_said) = (&open.body, "the zone says what came of it");
                        match of {
                            Of::Caches => {
                                Answer::Kept(caches::done(Done::of(body).expect(is_said)))
                            }
                            Of::Workers => {
                                let done = Serves::of(body).expect(is_said);
                                Answer::Served(service_workers::done(&done))
                            }
                            Of::Databases => {
                                let done = DatabaseDone::of(body).expect(is_said);
                                Answer::Databases(databases::done(&done))
                            }
                            Of::Weighs => {
                                let of = Weighed::of(body).expect(is_said);
                                Answer::Weighs(Weighs {
                                    caches: of.caches,
                                    databases: of.databases,
                                    workers: of.workers,
                                    room: of.room,
                                })
                            }
                            Of::Locks => {
                                Answer::Locks(locks::done(&LockDone::of(body).expect(is_said)))
                            }
                        }
                    }
                    End::Whole => Answer::Reply(Reply {
                        body: open.body.into(),
                        violates: open.violates,
                        referrer: open.referrer,
                        served: open.registration.map(Box::new),
                        ..open.reply
                    }),
                };
                let took = took.into();
                Some((open.document, open.number, Came::Answer { answer, took }))
            }
            message => unreachable!("{message:?} is about no request"),
        }
    }
}

/// Which request a message answers, and whether it is the last that does.
fn names(message: &ToRenderer) -> Option<(Request, bool)> {
    match message {
        ToRenderer::Answered { request, .. }
        | ToRenderer::AnswerHeader { request, .. }
        | ToRenderer::AnswerBytes { request, .. }
        | ToRenderer::Violates { request, .. }
        | ToRenderer::Loaded { request, .. }
        | ToRenderer::Served { request, .. }
        | ToRenderer::FrameIs { request, .. } => Some((*request, false)),
        ToRenderer::Ended { request, .. } => Some((*request, true)),
        ToRenderer::Stream { request, comes, .. } => {
            Some((*request, matches!(comes, Told::Ends { .. })))
        }
        _ => None,
    }
}

/// What a wait for a document comes to.
fn is_loaded(took: u32) -> Came {
    Came::Answer {
        answer: Answer::Elsewhere,
        took: took.into(),
    }
}

/// Infra §4.6 "isomorphic decode".
pub fn units(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| char::from(*byte)).collect()
}

/// Infra §4.6 "isomorphic encode" of a header's value, which has no greater unit.
pub fn bytes(text: &str) -> Vec<u8> {
    let byte = |c: char| u8::try_from(c).expect("a unit of a ByteString is a byte");
    text.chars().map(byte).collect()
}

/// Residual: a request that no message holds, by an address or a header beyond its limit or a body beyond `Request::BODY`, does not
/// leave. Shared memory that the zone makes takes its body, once a page is seen that sends one. Its document has a gap that says so.
fn asking(
    document: Document,
    (request, by): (Request, Option<Request>),
    ask: &Ask,
    body: Option<&[u8]>,
) -> Option<Vec<ToHost>> {
    let Sent {
        method,
        address,
        headers,
        body: _,
        mode,
        credentials,
        cache,
        redirect,
        integrity,
        guards,
        destination,
        by: _,
        policy,
        is_prefetch,
        keepalive,
        target,
        document: _,
        client,
        frame,
        loads: _,
        says: _,
        own: _,
        ahead_of: _,
        referrer,
        wants,
    } = &*ask.sent;
    let frame = match frame {
        Some(of) => Some(FrameOf {
            window: Navigable(of.window),
            name: Str::new(&of.name[..])?,
            sandbox: of.sandbox.into(),
            allow: Str::new(&of.allow[..])?,
            allows_full_screen: of.allows_full_screen,
            declared: Str::new(&of.declared[..])?,
            replaces: of.replaces,
            goes: of.goes,
        }),
        None => None,
    };
    let headers: Vec<_> = headers.iter().map(|of| (&of.0, bytes(&of.1))).collect();
    let size: usize = headers.iter().map(|of| of.0.len() + of.1.len()).sum();
    let count = body.map_or(0, <[u8]>::len);
    let words = |words: &String| words.split_ascii_whitespace().count();
    let words: usize = guards.iter().map(|of| words(&of.words)).sum();
    if size > Request::HEADERS
        || count > Request::BODY
        || guards.len() > Request::GUARDS as usize
        || words > Request::SOURCES
    {
        return None;
    }
    let mut messages = vec![ToHost::Ask {
        document,
        client: match client {
            From::Itself => Client::Itself,
            From::Blob => Client::Blob,
            From::Data => Client::Data,
            From::Frame => Client::Frame,
        },
        request,
        way: Way {
            forced: ask.marks.forced,
            pinned: ask.marks.pinned,
        },
        at: ask.at as u32,
        method: Str::new(method)?,
        address: Str::new(address)?,
        mode: match *mode {
            "same-origin" => Mode::SameOrigin,
            "no-cors" => Mode::NoCors,
            "cors" => Mode::Cors,
            "navigate" => Mode::Navigate,
            "websocket" => Mode::WebSocket,
            mode => unreachable!("a page asks nothing with the mode {mode}"),
        },
        credentials: credentials_mode(credentials),
        cache: match *cache {
            "default" => Cache::Default,
            "no-store" => Cache::NoStore,
            "reload" => Cache::Reload,
            "no-cache" => Cache::NoCache,
            "force-cache" => Cache::ForceCache,
            "only-if-cached" => Cache::OnlyIfCached,
            cache => unreachable!("no cache mode is {cache}"),
        },
        redirect: match *redirect {
            "follow" => Redirect::Follow,
            "error" => Redirect::Error,
            "manual" => Redirect::Manual,
            redirect => unreachable!("no redirect mode is {redirect}"),
        },
        destination: match *destination {
            For::None => Destination::None,
            For::Script => Destination::Script,
            For::Image | For::Drawing => Destination::Image,
            For::ImageSet => Destination::ImageSet,
            For::Style => Destination::Style,
            For::Json => Destination::Json,
            For::Text => Destination::Text,
            For::Font => Destination::Font,
            For::Track => Destination::Track,
            For::Frame => Destination::Frame,
            For::Audio => Destination::Audio,
            For::Video => Destination::Video,
            For::Socket => Destination::Socket,
            For::Events => Destination::Events,
            For::Worker => Destination::Worker,
            For::SharedWorker => Destination::SharedWorker,
            For::ServiceWorker => Destination::ServiceWorker,
            For::Report => Destination::Report,
            For::Own => Destination::Own,
            For::Document => Destination::Document,
        },
        by,
        policy: match *policy {
            "" => Policy::Unstated,
            "no-referrer" => Policy::NoReferrer,
            "no-referrer-when-downgrade" => Policy::NoReferrerWhenDowngrade,
            "same-origin" => Policy::SameOrigin,
            "origin" => Policy::Origin,
            "strict-origin" => Policy::StrictOrigin,
            "origin-when-cross-origin" => Policy::OriginWhenCrossOrigin,
            "strict-origin-when-cross-origin" => Policy::StrictOriginWhenCrossOrigin,
            "unsafe-url" => Policy::UnsafeUrl,
            policy => unreachable!("no referrer policy is {policy}"),
        },
        referrer: match referrer {
            Some(of) => Some(Str::new(&of[..])?),
            None => None,
        },
        is_prefetch: *is_prefetch,
        keepalive: *keepalive,
        target: match *target {
            "unknown" => None,
            "public" => Some(AddressSpace::Public),
            "local" => Some(AddressSpace::Local),
            "loopback" => Some(AddressSpace::Loopback),
            space => unreachable!("no address space is {space}"),
        },
        frame,
        integrity: Str::new(integrity)?,
        guards: guards.len() as u32,
        headers: u32::try_from(headers.len()).ok()?,
        bytes: body.map(|_| count as u32),
        wants: match wants {
            Wants::Whole => How::Whole,
            Wants::Pieces => How::Pieces,
            Wants::Sniffed => How::Sniffed,
        },
    }];
    for guard in guards {
        messages.push(ToHost::AskGuard {
            request,
            is_enforced: guard.is_enforced,
            own: Str::new(&guard.own[..])?,
            words: Str::new(&guard.words[..])?,
        });
    }
    for (name, value) in headers {
        messages.push(ToHost::AskHeader {
            request,
            name: Str::new(name)?,
            value: Bytes::new(value)?,
        });
    }
    for bytes in body.iter().flat_map(|body| body.chunks(ToRenderer::BODY)) {
        let bytes = Bytes::new(bytes).expect("a chunk is no longer");
        messages.push(ToHost::AskBytes { request, bytes });
    }
    Some(messages)
}

pub fn credentials_mode(of: &str) -> Credentials {
    match of {
        "omit" => Credentials::Omit,
        "same-origin" => Credentials::SameOrigin,
        "include" => Credentials::Include,
        of => unreachable!("no credentials mode is {of}"),
    }
}

/// What a file of sound or video says of itself, or a failure for the answer of a server that has none.
///
/// Residual. Not covered: a file is read once all of it came, and all of it comes. The next diff builds: `Cancel` behind the bytes that say
/// it, and the rest as it plays. Absence shows as: a page with a long video whose `loadedmetadata` comes late.
fn played(status: u16, body: &[u8]) -> Answer {
    if !(200..300).contains(&status) {
        return Answer::Failed;
    }
    Answer::Media(media::facts(body))
}
