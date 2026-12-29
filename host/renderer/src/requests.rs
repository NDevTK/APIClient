//! Requests between a renderer and the zone: what a page asks is gathered from its messages before anything judges it, and an
//! answer is divided into messages. Nothing here decides whether a request leaves.

use crate::Broken;
use apiclient_messages::caches::Does;
use apiclient_messages::databases;
use apiclient_messages::service_workers::{Does as Serves, Registration};
use apiclient_messages::streams::{Comes as Said, Ends, Wants};
use apiclient_messages::timing::Load;
use apiclient_messages::{
    Bytes, Cache, Client, Credentials, Destination, Document, End, Filter, FrameOf, Mode, Policy,
    Redirect, Request, Str, ToHost, ToRenderer, Way,
};
use url::Url;

/// What a page asks for, as its renderer says it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Asked {
    pub document: Document,
    pub client: Client,
    pub request: Request,
    pub way: Way,
    /// Milliseconds since the page began, by the page's own clock.
    pub at: u32,
    pub method: String,
    pub address: String,
    pub mode: Mode,
    pub credentials: Credentials,
    pub cache: Cache,
    pub redirect: Redirect,
    pub destination: Destination,
    /// The request of the style sheet or the script that names it, by the renderer's word.
    pub by: Option<Request>,
    pub policy: Policy,
    pub is_prefetch: bool,
    pub keepalive: bool,
    /// Of a request for a frame's document alone, which has the mode "navigate".
    pub frame: Option<FrameOf>,
    pub integrity: String,
    /// See `ToHost::Ask`. Not checked here.
    pub referrer: Option<String>,
    /// Each with whether it is enforced, its origin and its words.
    pub guards: Vec<(bool, String, String)>,
    pub headers: Vec<(String, Vec<u8>)>,
    pub body: Option<Vec<u8>>,
    /// What its document does to its caches, of one that asks for that and for nothing of a server.
    pub kept: Option<Does>,
    /// The same of its service workers.
    pub serves: Option<Serves>,
    /// The same of its databases.
    pub databases: Option<databases::Does>,
    pub wants: Wants,
}

/// Whether a request is for the script that a worker begins with, and not for one that a module among these imports.
pub fn is_first_of_worker(destination: &Destination, mode: &Mode) -> bool {
    let is_workers = matches!(
        destination,
        Destination::Worker | Destination::SharedWorker | Destination::ServiceWorker
    );
    is_workers && *mode == Mode::SameOrigin
}

/// One whose messages are not all there.
pub(crate) struct Asking {
    asked: Asked,
    /// How many of its guards, of its headers and how many bytes of its body are to come.
    guards: u32,
    headers: u32,
    bytes: usize,
    /// The bytes of the headers that came.
    size: usize,
}

impl Asking {
    /// The request that a `ToHost::Ask` begins.
    pub fn new(message: ToHost) -> Result<Asking, Broken> {
        let ToHost::Ask {
            document,
            client,
            request,
            way,
            at,
            method,
            address,
            mode,
            credentials,
            cache,
            redirect,
            destination,
            by,
            policy,
            referrer,
            is_prefetch,
            keepalive,
            frame,
            integrity,
            guards,
            headers,
            bytes,
            wants,
        } = message
        else {
            unreachable!("only an Ask begins a request");
        };
        let count = bytes.unwrap_or(0) as usize;
        let is_frames = destination == Destination::Frame;
        let is_one = is_frames == frame.is_some()
            && match mode {
                // A service worker has the request of a navigation, and asks for that, or has it sent beside the event.
                Mode::Navigate => {
                    let is_workers = matches!(destination, Destination::None | Destination::Serves);
                    is_frames || is_workers
                }
                _ => !is_frames,
            }
            && (!is_frames || matches!(client, Client::Itself | Client::Frame))
            && (destination == Destination::Socket) == (mode == Mode::WebSocket)
            && match destination {
                Destination::None | Destination::Serves => true,
                Destination::Events => wants == Wants::Pieces,
                _ => wants == Wants::Whole,
            };
        // By number the zone has the address: see `FrameGoes`.
        let is_by_number = frame.as_ref().is_some_and(|frame| frame.goes != 0);
        let is_one = is_one && (is_by_number || Url::parse(&address, None).is_some());
        if count > Request::BODY || guards > Request::GUARDS || !is_one {
            return Err(Broken::Request(request));
        }
        Ok(Asking {
            asked: Asked {
                document,
                client,
                request,
                way,
                at,
                method: method.to_string(),
                address: address.to_string(),
                mode,
                credentials,
                cache,
                redirect,
                destination,
                by,
                policy,
                referrer: referrer.map(|of| of.to_string()),
                is_prefetch,
                keepalive,
                frame,
                integrity: integrity.to_string(),
                guards: Vec::new(),
                headers: Vec::new(),
                body: bytes.map(|_| Vec::new()),
                kept: None,
                serves: None,
                databases: None,
                wants,
            },
            guards,
            headers,
            bytes: count,
            size: 0,
        })
    }

    /// Takes the next message, which can only be of this request.
    pub fn hear(&mut self, message: &ToHost) -> Result<(), Broken> {
        let wrong = Broken::Request(self.asked.request);
        match message {
            ToHost::AskGuard {
                request,
                is_enforced,
                own,
                words,
            } if *request == self.asked.request && self.guards > 0 => {
                self.guards -= 1;
                let guard = (*is_enforced, own.to_string(), words.to_string());
                self.asked.guards.push(guard);
                Ok(())
            }
            ToHost::AskHeader {
                request,
                name,
                value,
            } if *request == self.asked.request && self.guards == 0 && self.headers > 0 => {
                self.headers -= 1;
                self.size += name.len() + value.len();
                if self.size > Request::HEADERS {
                    return Err(wrong);
                }
                let header = (name.to_string(), value.to_vec());
                self.asked.headers.push(header);
                Ok(())
            }
            ToHost::AskBytes { request, bytes }
                if *request == self.asked.request
                    && (self.guards, self.headers) == (0, 0)
                    && !bytes.is_empty() =>
            {
                self.bytes = self.bytes.checked_sub(bytes.len()).ok_or(wrong)?;
                let body = self.asked.body.as_mut();
                body.expect("it has bytes to come").extend_from_slice(bytes);
                Ok(())
            }
            _ => Err(wrong),
        }
    }

    pub fn is_whole(&self) -> bool {
        (self.guards, self.headers, self.bytes) == (0, 0, 0)
    }

    pub fn whole(mut self) -> Result<Asked, Broken> {
        if self.asked.destination == Destination::Kept {
            let does = Does::of(&self.asked.body.take().unwrap_or_default());
            let does = does.map_err(|_| Broken::Request(self.asked.request))?;
            self.asked.kept = Some(does);
        }
        if self.asked.destination == Destination::Databases {
            let does = databases::Does::of(&self.asked.body.take().unwrap_or_default());
            let does = does.map_err(|_| Broken::Request(self.asked.request))?;
            self.asked.databases = Some(does);
        }
        if self.asked.destination == Destination::Serves {
            let does = Serves::of(&self.asked.body.take().unwrap_or_default());
            let does = does.map_err(|_| Broken::Request(self.asked.request))?;
            self.asked.serves = Some(does);
        }
        Ok(self.asked)
    }
}

/// What a request came to, for the renderer that asked.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Answer {
    Reply(Reply),
    Failed,
    /// It failed since an address behind a redirect did not match these of its guards, of which one is enforced.
    Forbidden(Vec<u32>),
    Unsent,
    /// The document of a frame is in another renderer.
    Elsewhere,
}

impl Answer {
    /// What a page hears of its caches or its service workers: these bytes.
    pub fn of_kept(body: Vec<u8>) -> Answer {
        Answer::Reply(Reply {
            address: String::new(),
            redirected: false,
            filter: Filter::Basic,
            status: 200,
            status_text: Vec::new(),
            headers: Vec::new(),
            body,
            violates: Vec::new(),
            referrer: String::new(),
            load: Box::new(Load::none()),
            served: None,
        })
    }
}

/// What the zone lets a page have of a response.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Reply {
    pub address: String,
    pub redirected: bool,
    pub filter: Filter,
    pub status: u16,
    pub status_text: Vec<u8>,
    pub headers: Vec<(String, Vec<u8>)>,
    pub body: Vec<u8>,
    /// Those of its guards that an address behind a redirect did not match.
    pub violates: Vec<u32>,
    /// The `document.referrer` of a document that it brings.
    pub referrer: String,
    pub load: Box<Load>,
    /// The registration whose service worker serves a document or a worker that it brings.
    pub served: Option<Box<Registration>>,
}

impl Reply {
    /// See [`stays`].
    pub fn stays(&self) -> bool {
        stays(self.status.into())
    }
}

/// Whether a navigation whose reply has this status goes nowhere: HTML §7.4.2.2.
pub(crate) fn stays(status: u32) -> bool {
    matches!(status, 204 | 205)
}

/// The messages of an answer that took so many milliseconds. One that no message holds, by an address, a status text or a header
/// that is too long, has failed.
///
/// Residual: such an answer is one that Chrome takes, which has no limit but that of all headers together. It wants a piece of a
/// header as a message; until then the page of a server that sends one has an error in its place.
pub(crate) fn messages(request: Request, answer: Answer, took: u32) -> Vec<ToRenderer> {
    let end = match answer {
        Answer::Failed => End::Failed,
        Answer::Forbidden(which) => {
            let mut messages: Vec<ToRenderer> = violates(request, which).collect();
            messages.push(ended(request, End::Failed, took));
            return messages;
        }
        Answer::Unsent => End::Unsent,
        Answer::Elsewhere => End::Elsewhere,
        Answer::Reply(reply) => match told(request, reply) {
            Some(mut messages) => {
                messages.push(ended(request, End::Whole, took));
                return messages;
            }
            None => End::Failed,
        },
    };
    vec![ended(request, end, took)]
}

/// What comes of an answer that is told as it comes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Comes {
    /// Without its body.
    Head(Reply),
    Bytes(Bytes<{ ToRenderer::BODY }>),
    /// With how long the body was before its codings, 0 where nobody may know.
    Ends(Ends, u64),
    /// See [`Answer::Forbidden`].
    Forbidden(Vec<u32>),
}

impl Comes {
    /// The head, or that it is refused, where no message holds it: see [`messages`].
    pub fn head(reply: Reply) -> Comes {
        debug_assert!(reply.body.is_empty(), "the body comes behind it");
        match told(Request::default(), reply.clone()) {
            Some(_) => Comes::Head(reply),
            None => Comes::Ends(Ends::Refused, 0),
        }
    }

    /// These bytes in as many pieces as they take.
    pub fn bytes(bytes: &[u8]) -> impl Iterator<Item = Comes> {
        let pieces = bytes.chunks(ToRenderer::BODY).map(Bytes::new);
        pieces.map(|piece| Comes::Bytes(piece.expect("a chunk is no longer")))
    }

    /// The messages that say it, so many milliseconds behind the asking.
    pub(crate) fn messages(self, request: Request, took: u32) -> Vec<ToRenderer> {
        let (mut messages, comes) = match self {
            Comes::Head(reply) => {
                let head = told(request, reply).expect("`Comes::head` looked");
                (head, Said::Head)
            }
            Comes::Bytes(bytes) => (Vec::new(), Said::Bytes { bytes }),
            Comes::Ends(how, length) => (Vec::new(), Said::Ends { how, length }),
            Comes::Forbidden(which) => (
                violates(request, which).collect(),
                Said::Ends {
                    how: Ends::Refused,
                    length: 0,
                },
            ),
        };
        messages.push(ToRenderer::Stream {
            request,
            took,
            comes,
        });
        messages
    }
}

fn violates(request: Request, which: Vec<u32>) -> impl Iterator<Item = ToRenderer> {
    which
        .into_iter()
        .map(move |guard| ToRenderer::Violates { request, guard })
}

fn ended(request: Request, end: End, took: u32) -> ToRenderer {
    ToRenderer::Ended { request, end, took }
}

fn told(request: Request, reply: Reply) -> Option<Vec<ToRenderer>> {
    let mut messages: Vec<ToRenderer> = violates(request, reply.violates).collect();
    if let Some(served) = reply.served {
        let bytes = served.bytes();
        let mut pieces = bytes.chunks(ToRenderer::BODY).peekable();
        while let Some(piece) = pieces.next() {
            let bytes = Bytes::new(piece).expect("a chunk is no longer");
            let last = pieces.peek().is_none();
            messages.push(ToRenderer::Served {
                request,
                bytes,
                last,
            });
        }
    }
    messages.push(ToRenderer::Answered {
        request,
        address: Str::new(reply.address)?,
        redirected: reply.redirected,
        filter: reply.filter,
        status: reply.status.into(),
        status_text: Bytes::new(reply.status_text)?,
        headers: u32::try_from(reply.headers.len()).ok()?,
    });
    for (name, value) in reply.headers {
        messages.push(ToRenderer::AnswerHeader {
            request,
            name: Str::new(name)?,
            value: Bytes::new(value)?,
        });
    }
    for bytes in reply.body.chunks(ToRenderer::BODY) {
        let bytes = Bytes::new(bytes).expect("a chunk is no longer");
        messages.push(ToRenderer::AnswerBytes { request, bytes });
    }
    let load = *reply.load;
    messages.push(ToRenderer::Loaded { request, load });
    Some(messages)
}
