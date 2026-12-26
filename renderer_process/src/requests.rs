//! What the documents of this renderer ask of the zone, and its answers as they come.

use crate::images::Files;
use apiclient_messages::{
    Bytes, Cache, Credentials, Destination, Document, End, Filter, Mode, Redirect, Request, Str,
    ToHost, ToRenderer, Way,
};
use renderer_solver::{Answer, Ask, Came, Destination as For, Filter as Seen, Reply, Sent};
use std::collections::HashMap;
use std::sync::Arc;

/// A request that has no answer yet.
struct Open {
    document: Document,
    /// Its number in the document's solver.
    number: u32,
    is_image: bool,
    is_media: bool,
    /// The answer as far as it came.
    reply: Reply,
}

pub struct Requests {
    last: u32,
    open: HashMap<Request, Open>,
    /// Which each request of a document's solver became, by its number there. They stay, since a later record may name one.
    numbers: HashMap<(Document, u32), Request>,
    files: Arc<Files>,
}

impl Requests {
    pub fn new(files: Arc<Files>) -> Requests {
        Requests {
            last: 0,
            open: HashMap::new(),
            numbers: HashMap::new(),
            files,
        }
    }

    /// The messages that ask for it, or none where a message does not hold it, and then it does not leave.
    pub fn ask(&mut self, document: Document, ask: &Ask) -> Option<Vec<ToHost>> {
        let request = Request(self.last + 1);
        let messages = asking(document, request, ask)?;
        self.last += 1;
        let open = Open {
            document,
            number: ask.number,
            is_image: ask.sent.destination == For::Image,
            is_media: matches!(ask.sent.destination, For::Audio | For::Video),
            reply: Reply::default(),
        };
        self.open.insert(request, open);
        self.numbers.insert((document, ask.number), request);
        Some(messages)
    }

    /// The zone's number of a request, or none for one that was never asked for.
    pub fn number(&self, document: Document, number: u32) -> Option<Request> {
        self.numbers.get(&(document, number)).copied()
    }

    /// Takes a message about a request. With its last one: whose it was, its number there, and what came of it.
    pub fn hear(&mut self, message: ToRenderer) -> Option<(Document, u32, Came)> {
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
                self.open.get_mut(&request).expect(OPEN).reply = Reply {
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
            ToRenderer::AnswerBytes { request, bytes } => {
                let reply = &mut self.open.get_mut(&request).expect(OPEN).reply;
                reply.body.extend_from_slice(&bytes);
                None
            }
            ToRenderer::Ended { request, end, took } => {
                let open = self.open.remove(&request).expect(OPEN);
                let answer = match end {
                    End::Unsent => return Some((open.document, open.number, Came::Unsent)),
                    End::Failed => Answer::Failed,
                    End::Whole if open.is_image => match self.files.read(open.reply.body) {
                        Some((size, name)) => Answer::Image { size, name },
                        None => Answer::Failed,
                    },
                    End::Whole if open.is_media => played(&open.reply),
                    End::Whole => Answer::Reply(open.reply),
                };
                let took = took.into();
                Some((open.document, open.number, Came::Answer { answer, took }))
            }
            message => unreachable!("{message:?} is about no request"),
        }
    }
}

/// Infra §4.6 "isomorphic decode".
fn units(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| char::from(*byte)).collect()
}

/// Infra §4.6 "isomorphic encode" of a header's value, which has no greater unit.
fn bytes(text: &str) -> Vec<u8> {
    let byte = |c: char| u8::try_from(c).expect("a unit of a ByteString is a byte");
    text.chars().map(byte).collect()
}

/// Residual: a request that no message holds, by an address or a header beyond its limit or a body beyond `Request::BODY`, does not
/// leave. Shared memory that the zone makes takes its body, once a page is seen that sends one. Its document has a gap that says so.
fn asking(document: Document, request: Request, ask: &Ask) -> Option<Vec<ToHost>> {
    let Sent {
        method,
        address,
        headers,
        body,
        mode,
        credentials,
        cache,
        redirect,
        integrity,
        destination,
        is_prefetch,
        // Residual: the zone is not told, so what is under way ends with the page. The message that says it comes with those of a page's
        // end; until then what a page sends as it is left may not arrive.
        keepalive: _,
    } = &*ask.sent;
    let headers: Vec<_> = headers.iter().map(|of| (&of.0, bytes(&of.1))).collect();
    let size: usize = headers.iter().map(|of| of.0.len() + of.1.len()).sum();
    let count = body.as_ref().map_or(0, Vec::len);
    if size > Request::HEADERS || count > Request::BODY {
        return None;
    }
    let mut messages = vec![ToHost::Ask {
        document,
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
            For::Image => Destination::Image,
            For::Style => Destination::Style,
            For::Json => Destination::Json,
            For::Text => Destination::Text,
            For::Font => Destination::Font,
            For::Track => Destination::Track,
            For::Frame => Destination::Frame,
            For::Audio => Destination::Audio,
            For::Video => Destination::Video,
            For::Document => unreachable!("a page leaves for a document"),
        },
        is_prefetch: *is_prefetch,
        integrity: Str::new(integrity)?,
        headers: u32::try_from(headers.len()).ok()?,
        bytes: body.as_ref().map(|_| count as u32),
    }];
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
fn played(reply: &Reply) -> Answer {
    if !(200..300).contains(&reply.status) {
        return Answer::Failed;
    }
    let facts = media::facts(&reply.body);
    Answer::Media(facts.map(|of| (of.size.unwrap_or_default(), of.duration)))
}
