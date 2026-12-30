//! What a renderer may say, by what it was told. It holds no process, so a fuzzer drives it alone.

use crate::requests::{Asked, Asking, is_first_of_worker, stays};
use crate::sockets::Socket;
use apiclient_messages::fonts::File;
use apiclient_messages::picture::{Bar, Bars, Frame, Ground, TILES, UNSHOWN};
use apiclient_messages::records::{Composed, Content, Long, Record, Step, Words};
use apiclient_messages::streams::Comes;
use apiclient_messages::visit::{Did, Input};
use apiclient_messages::windows::ROOM;
use apiclient_messages::{
    Destination, Document, End, Mode, Paths, Reader, Request, ToHost, ToRenderer, Waits, Way,
    Wrong, frame,
};
use std::collections::{HashMap, HashSet};

/// How a renderer broke the conversation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Broken {
    /// Its bytes are no message.
    Bytes(Wrong),
    /// It named a document that it was not given.
    Unknown(Document),
    /// It spoke of a document that was at rest, or let one rest whose bytes it does not have, or broke off what it said of it in
    /// parts, or said more than there may be, or had inputs that it was not given.
    Order(Document),
    /// It said of a document what only a renderer of its other paths says.
    Paths(Document),
    /// An attack that it found opens no page.
    Attack(Document),
    /// It gave a request a number that is not greater than all before it, or did not say all of it in its order and nothing else,
    /// or more than a request may have, or an address that is none.
    Request(Request),
    /// It gave a question about fonts a number that is not greater than those before it, or asked for a file that it was not given or
    /// has asked for.
    Font(u32),
    /// It gave a frame another number than the next, or drew one more than may wait to be shown, or a tile where the shared memory has none.
    Frame(u32),
    /// It said more than the zone keeps of one renderer.
    Much,
    /// It does not read what the zone says, or the person did not wait for it.
    Silent,
    /// It ended its stream inside of a message.
    Cut,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// It was not sent all of what it finds.
    Opening,
    /// Its bytes come, or did.
    Solving,
    Resting,
}

/// What a renderer said, in as many messages as it took.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Heard {
    /// Any message but those of a request.
    Said(Box<ToHost>),
    Asked(Box<Asked>),
    Long(Document, Box<Long>),
}

/// What is being said in more than one message, which nothing else comes between.
enum Half {
    Asking(Box<Asking>),
    Long(Document, Vec<u8>),
}

/// The most bytes of what a renderer says that the zone keeps: its records, gaps, findings and the heads of its requests, which stand
/// in the store or in a table as long as the page does.
///
/// A placeholder: what the pages of a real site say in all was not measured. The records of one are thousands of a few kilobytes.
const KEPT: usize = 256 << 20;
/// What one message takes beside its bytes, where it stands in a table.
const ENTRY: usize = 256;

#[derive(Default)]
pub struct Conversation {
    reader: Reader<ToHost>,
    /// How many bytes it said of these.
    kept: usize,
    /// How much of messages for other renderers it said that it was not told to have gone on: see `windows::ROOM`.
    posted: u32,
    documents: HashMap<Document, State>,
    /// Those whose bytes are not all there, and those beside another one that were not sent all of what they find.
    reads: HashSet<Document>,
    opening: HashSet<Document>,
    /// Those of which it runs the visit alone, and those of which it runs all paths.
    paths: HashMap<Document, Paths>,
    half: Option<Half>,
    /// Those of pickers, which say nothing but what is seen of them.
    pickers: HashSet<Document>,
    /// The page that each other document is in, of a frame or beside its first, by the number of that.
    pages: HashMap<Document, Document>,
    /// The number of the last request, and those that have no answer yet.
    last: Request,
    open: HashMap<Request, Open>,
    /// Those whose documents its frames show from other renderers, by the documents that asked.
    far: HashMap<Request, Document>,
    /// The sockets that it asked for.
    sockets: HashMap<Request, Socket>,
    /// The answers that come in pieces, each with how many of its bytes were told and not taken.
    streams: HashMap<Request, (Document, usize)>,
    /// The number of its last question about fonts, those that have no answer yet, and the files it was given and has not asked for.
    last_ask: u32,
    asks: HashSet<u32>,
    files: HashMap<File, Asks>,
    /// The number of the last frame of each document, and of the last that was shown.
    frames: HashMap<Document, [u32; 2]>,
    /// Of how many units each text is that the records of a document name, by its number.
    texts: HashMap<Document, Vec<u32>>,
    /// How many questions were said that led the paths of each document.
    questions: HashMap<Document, u32>,
    /// How many inputs each document was given.
    inputs: HashMap<Document, u32>,
}

/// A request without its answer: who asked, and what for, with the number of the document that it brings once this is there.
struct Open {
    document: Document,
    brings: Brings,
    comes: Option<Document>,
}

/// Whether the reply to a request is a document to the zone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Brings {
    Nothing,
    /// The document of a frame, which may be in another renderer.
    Frame,
    Worker,
}

impl Brings {
    fn of(destination: &Destination, mode: &Mode) -> Brings {
        match destination {
            Destination::Frame => Brings::Frame,
            _ if is_first_of_worker(destination, mode) => Brings::Worker,
            _ => Brings::Nothing,
        }
    }
}

/// What a renderer did with a font file that it knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Asks {
    Nothing,
    Asked,
    Has,
}

/// Whether each place among the parts of a frame that it names is one that it has, as is each pixel of a bar: the window looks there without
/// another look. Every field stands here, so that one more is not forgotten. The others are numbers, of which the window takes any.
fn names_what_it_has(frame: &Frame) -> bool {
    let Frame {
        scrollers,
        stickies,
        layers,
        tiles,
        backdrops,
        embeds,
        groups,
        bars,
        number: _,
        at: _,
        width: _,
        height: _,
        left: _,
        top: _,
        wheels: _,
        across: _,
        down: _,
        thumb: _,
        track: _,
        holds: _,
        writes: _,
        lines: _,
        letters: _,
        map: _,
        ground: _,
    } = frame;
    // Each is moved by one that is before it, or by what sticks in one that is, so that no two move each other.
    let is_scroller = |on: &Ground, before: usize| match on {
        Ground::Page => true,
        Ground::Scroller { at } => (*at as usize) < before,
        Ground::Window | Ground::Sticky { .. } => false,
    };
    let stands = |on: &Ground, before: usize| match on {
        Ground::Window => true,
        Ground::Sticky { at } => {
            let own = stickies.get(*at as usize);
            own.is_some_and(|own| is_scroller(&own.on, before))
        }
        on => is_scroller(on, before),
    };
    let has_bars = |of: &Bars| (of.place as usize) < TILES && of.parts.iter().all(Bar::is_whole);
    let is_layer = |of: u32| (of as usize) < layers.len();
    (scrollers.iter().enumerate()).all(|(at, of)| stands(&of.on, at))
        && stickies.iter().all(|of| is_scroller(&of.on, scrollers.len()))
        && layers.iter().all(|of| stands(&of.on, scrollers.len()))
        && (tiles.iter()).all(|of| (of.place as usize) < TILES && is_layer(of.layer))
        && backdrops.iter().all(|of| is_layer(of.layer))
        && embeds.iter().all(|of| is_layer(of.layer))
        && bars.iter().all(has_bars)
        // Each group ends before the next begins.
        && groups.is_sorted_by(|a, b| a.end <= b.first)
        && groups.iter().all(|of| of.first < of.end && of.end as usize <= layers.len())
}

impl Conversation {
    /// Records what the zone is about to say. The zone's own order is checked: it is this program's.
    pub fn say(&mut self, message: &ToRenderer) {
        if let ToRenderer::Input {
            input: Input::PostsTaken { weight },
            ..
        } = message
        {
            let left = self.posted.checked_sub(*weight);
            self.posted = left.expect("it posted what went on");
        }
        let (document, from, to) = match message {
            ToRenderer::Answered {
                request, status, ..
            } => {
                let open = self.open.get(request).expect("it has its answer");
                let is_one = match open.brings {
                    Brings::Nothing => false,
                    Brings::Frame => !stays(*status),
                    Brings::Worker => true,
                };
                assert_eq!(is_one, open.comes.is_some(), "{message:?}");
                return;
            }
            ToRenderer::AnswerHeader { request, .. }
            | ToRenderer::AnswerBytes { request, .. }
            | ToRenderer::Loaded { request, .. }
            | ToRenderer::Served { request, .. }
            | ToRenderer::Violates { request, .. } => {
                assert!(self.open.contains_key(request), "it has its answer");
                return;
            }
            ToRenderer::FrameIs {
                request, document, ..
            } => {
                let is_known = self.documents.contains_key(document);
                assert!(
                    !is_known && !self.pages.contains_key(document),
                    "{document:?}"
                );
                let open = self.open.get_mut(request).expect("it has its answer");
                let is_one = open.brings != Brings::Nothing;
                assert!(is_one && open.comes.is_none(), "{message:?}");
                open.comes = Some(*document);
                return;
            }
            ToRenderer::Ended { request, end, .. } => {
                let open = self.open.remove(request).expect("it has its answer");
                if let Some(socket) = self.sockets.get_mut(request) {
                    socket.ends();
                }
                match (end, open.comes) {
                    (End::Whole, Some(document)) => {
                        let page = self.page(open.document);
                        self.pages.insert(document, page);
                    }
                    (End::Elsewhere, comes) => {
                        let is_frames = open.brings == Brings::Frame;
                        assert!(is_frames && comes.is_none(), "{message:?}");
                        self.far.insert(*request, open.document);
                    }
                    _ => {}
                }
                return;
            }
            // It may be gone by what the renderer said meanwhile.
            ToRenderer::FrameLoaded { .. } => return,
            ToRenderer::Socket { request, hears, .. } => {
                self.open.remove(request);
                let socket = self.sockets.get_mut(request);
                socket.expect("it was asked for").say(hears);
                return;
            }
            ToRenderer::Stream { request, comes, .. } => {
                let last = self.streams.get_mut(request);
                match comes {
                    Comes::Head => {
                        let open = self.open.remove(request).expect("it has its answer");
                        self.streams.insert(*request, (open.document, 0));
                    }
                    Comes::Bytes { bytes } => {
                        last.expect("its head was told").1 += bytes.len();
                    }
                    Comes::Ends { .. } => {
                        let had_head = self.streams.remove(request).is_some();
                        let was_open = self.open.remove(request).is_some();
                        assert!(had_head != was_open, "{message:?}");
                    }
                }
                return;
            }
            ToRenderer::Face { ask, font } => {
                assert!(self.asks.remove(ask), "the question {ask} has its answer");
                if let Some(font) = font {
                    self.files.entry(font.file).or_insert(Asks::Nothing);
                }
                return;
            }
            ToRenderer::FontBytes { file, .. } => {
                let was = self.files.insert(*file, Asks::Has);
                assert_eq!(was, Some(Asks::Asked), "{file:?} was not asked for");
                return;
            }
            ToRenderer::Shown {
                document, frame, ..
            } => {
                let [last, shown] = self.frames.entry(*document).or_default();
                assert!(
                    (*shown..=*last).contains(frame),
                    "frame {frame} was not drawn, or one behind it was shown"
                );
                *shown = *frame;
                return;
            }
            ToRenderer::Input { document, .. }
            | ToRenderer::Content {
                document,
                last: true,
                ..
            }
            | ToRenderer::Posted {
                document,
                last: true,
                ..
            }
            | ToRenderer::Goes {
                document,
                last: true,
                ..
            }
            | ToRenderer::Stores {
                document,
                last: true,
                ..
            }
            | ToRenderer::Pasted {
                document,
                last: true,
                ..
            } => {
                let page = self.page(*document);
                let state = self.documents.get(&page);
                let stands = matches!(state, Some(State::Solving | State::Resting));
                let is_visit = self.paths.get(&page) == Some(&Paths::Visit);
                // What the visit heard of other renderers, the solver's path that nobody forced hears too.
                let is_others = match message {
                    ToRenderer::Posted { .. } | ToRenderer::Stores { .. } => true,
                    ToRenderer::Input { input, .. } => {
                        matches!(input, Input::Windows { .. } | Input::PortCloses { .. })
                    }
                    _ => false,
                };
                assert!(
                    stands && (is_visit || is_others),
                    "{document:?} has no person before it"
                );
                *self.inputs.entry(page).or_default() += 1;
                if let ToRenderer::Input {
                    input: Input::Stands { document, .. },
                    ..
                } = message
                {
                    let was = self.pages.insert(*document, page);
                    assert!(was.is_none(), "{document:?} is known");
                }
                return;
            }
            ToRenderer::Joins { document, page, .. }
            | ToRenderer::Picker { document, page, .. } => {
                let is_known =
                    self.documents.contains_key(document) || self.pages.contains_key(document);
                assert!(!is_known, "{document:?} is known");
                let is_visit = self.paths.get(page) == Some(&Paths::Visit);
                let is_seen = matches!(message, ToRenderer::Picker { .. });
                assert!(is_visit || !is_seen, "{page:?} has no person before it");
                self.pages.insert(*document, *page);
                match message {
                    ToRenderer::Picker { .. } => {
                        self.pickers.insert(*document);
                        *self.inputs.entry(*page).or_default() += 1;
                    }
                    _ => _ = self.opening.insert(*document),
                }
                return;
            }
            ToRenderer::Opens { document, last, .. } if self.opening.contains(document) => {
                if *last {
                    self.opening.remove(document);
                    self.reads.insert(*document);
                }
                return;
            }
            ToRenderer::Content { .. }
            | ToRenderer::Posted { .. }
            | ToRenderer::Goes { .. }
            | ToRenderer::Stores { .. }
            | ToRenderer::Pasted { .. }
            | ToRenderer::Compose { .. }
            | ToRenderer::ComposeStops { .. }
            | ToRenderer::File { .. }
            | ToRenderer::FileBytes { .. } => {
                return;
            }
            ToRenderer::Commit {
                document, paths, ..
            } => {
                self.paths.insert(*document, paths.clone());
                (document, None, State::Opening)
            }
            ToRenderer::Opens { document, last, .. } => {
                let to = if *last {
                    self.reads.insert(*document);
                    State::Solving
                } else {
                    State::Opening
                };
                (document, Some(State::Opening), to)
            }
            ToRenderer::Body { document, last, .. } => {
                let is_open = match last {
                    true => self.reads.remove(document),
                    false => self.reads.contains(document),
                };
                assert!(is_open, "{document:?} has all of its bytes");
                return;
            }
            ToRenderer::Solve { document, .. } => (document, Some(State::Resting), State::Solving),
        };
        let was = self.documents.insert(*document, to);
        assert_eq!(was, from, "{message:?} is sent out of its order");
    }

    /// The messages that end in these bytes, up to the first that breaks the conversation. Nothing is to be read behind it.
    pub fn hear(&mut self, bytes: &[u8]) -> (Vec<Heard>, Result<(), Broken>) {
        self.reader.push(bytes);
        let mut said = Vec::new();
        loop {
            match self.reader.take().map_err(Broken::Bytes) {
                Ok(None) => return (said, Ok(())),
                Ok(Some(message)) => {
                    match self.judge_size(&message).and_then(|()| self.take(message)) {
                        Ok(heard) => said.extend(heard),
                        Err(broken) => return (said, Err(broken)),
                    }
                }
                Err(broken) => return (said, Err(broken)),
            }
        }
    }

    /// The stream ended.
    pub fn closed(&self) -> Result<(), Broken> {
        let is_between = self.reader.is_between() && self.half.is_none();
        is_between.then_some(()).ok_or(Broken::Cut)
    }

    /// Counts what the zone keeps of a message: neither a request's body, which goes once it is sent, nor what the page did, which
    /// goes once it is done.
    fn judge_size(&mut self, message: &ToHost) -> Result<(), Broken> {
        let size = match message {
            ToHost::AskBytes { .. }
            | ToHost::Resting { .. }
            | ToHost::Drawn { .. }
            | ToHost::Socket { .. }
            | ToHost::Cancel { .. }
            | ToHost::Taken { .. }
            | ToHost::Moves { .. }
            | ToHost::IsDrawn { .. }
            | ToHost::FrameGone { .. }
            | ToHost::FrameSized { .. } => 0,
            ToHost::Part { bytes, .. } => bytes.len(),
            message => ENTRY + frame(message).len(),
        };
        self.kept += size;
        (self.kept <= KEPT).then_some(()).ok_or(Broken::Much)
    }

    fn take(&mut self, message: ToHost) -> Result<Option<Heard>, Broken> {
        // The thread that draws says these, so they stand between the parts of what the page's says too.
        match &message {
            ToHost::Drawn { document, frame } => {
                self.judge_frame(*document, frame)?;
                return Ok(Some(Heard::Said(Box::new(message))));
            }
            ToHost::IsDrawn { document, .. } => {
                self.judge(*document, &message)?;
                self.judge_paths(*document, Paths::Visit)?;
                return Ok(Some(Heard::Said(Box::new(message))));
            }
            _ => {}
        }
        let half = match (self.half.take(), message) {
            (Some(Half::Asking(mut asking)), message) => {
                asking.hear(&message)?;
                Half::Asking(asking)
            }
            (Some(Half::Long(document, bytes)), message) => match message {
                ToHost::Part { document: of, .. } if of == document => {
                    return self.part(document, bytes, &message);
                }
                _ => return Err(Broken::Order(document)),
            },
            (None, message) => match message {
                ToHost::Ask {
                    document,
                    request,
                    way: Way { forced, pinned },
                    ref destination,
                    ref mode,
                    ..
                } => {
                    let brings = Brings::of(destination, mode);
                    self.judge(document, &message)?;
                    if forced || pinned {
                        self.judge_paths(document, Paths::All)?;
                    }
                    // In their order, so each up to the last was made.
                    if self.last.0.checked_add(1) != Some(request.0) {
                        return Err(Broken::Request(request));
                    }
                    self.last = request;
                    if *destination == Destination::Socket {
                        self.sockets.insert(request, Socket::new(document));
                    }
                    let open = Open {
                        document,
                        brings,
                        comes: None,
                    };
                    self.open.insert(request, open);
                    Half::Asking(Box::new(Asking::new(message)?))
                }
                ToHost::AskGuard { request, .. }
                | ToHost::AskHeader { request, .. }
                | ToHost::AskBytes { request, .. } => {
                    return Err(Broken::Request(request));
                }
                ToHost::Crashed { .. } => return Ok(Some(Heard::Said(Box::new(message)))),
                ToHost::AskFace { ask, .. } => {
                    if ask <= self.last_ask {
                        return Err(Broken::Font(ask));
                    }
                    self.last_ask = ask;
                    self.asks.insert(ask);
                    return Ok(Some(Heard::Said(Box::new(message))));
                }
                ToHost::AskFont { file } => {
                    let was = self.files.get_mut(&file);
                    let was = was.filter(|was| **was == Asks::Nothing);
                    *was.ok_or(Broken::Font(file.0))? = Asks::Asked;
                    return Ok(Some(Heard::Said(Box::new(message))));
                }
                ToHost::Part { document, .. } => {
                    self.judge(document, &message)?;
                    return self.part(document, Vec::new(), &message);
                }
                ToHost::FrameGone { document, request } => {
                    self.judge(document, &message)?;
                    self.judge_paths(document, Paths::Visit)?;
                    if self.far.remove(&request) != Some(document) {
                        return Err(Broken::Request(request));
                    }
                    return Ok(Some(Heard::Said(Box::new(message))));
                }
                ToHost::FrameSized {
                    document, request, ..
                } => {
                    self.judge(document, &message)?;
                    self.judge_paths(document, Paths::Visit)?;
                    if self.far.get(&request) != Some(&document) {
                        return Err(Broken::Request(request));
                    }
                    return Ok(Some(Heard::Said(Box::new(message))));
                }
                // At rest as well: a message that waited for room goes on.
                ToHost::Socket { request, ref says } => {
                    let of = self.sockets.get(&request).map(Socket::document);
                    self.judge_paths(of.ok_or(Broken::Request(request))?, Paths::Visit)?;
                    let socket = self.sockets.get_mut(&request).expect("just seen");
                    let is_heard = socket.hear(says).ok_or(Broken::Request(request))?;
                    return Ok(is_heard.then(|| Heard::Said(Box::new(message))));
                }
                // What it says of one that has its last word crossed that.
                ToHost::Cancel { request } => {
                    if request > self.last || self.sockets.contains_key(&request) {
                        return Err(Broken::Request(request));
                    }
                    let open = self.open.get(&request).map(|open| open.document);
                    let stream = || self.streams.get(&request).map(|(document, _)| *document);
                    let Some(document) = open.or_else(stream) else {
                        return Ok(None);
                    };
                    self.judge_paths(document, Paths::Visit)?;
                    return Ok(Some(Heard::Said(Box::new(message))));
                }
                ToHost::Taken { request, bytes } => {
                    let Some((document, untaken)) = self.streams.get_mut(&request) else {
                        let was = request <= self.last && !self.open.contains_key(&request);
                        return was.then_some(None).ok_or(Broken::Request(request));
                    };
                    let left = untaken.checked_sub(bytes as usize);
                    *untaken = left.ok_or(Broken::Request(request))?;
                    let document = *document;
                    self.judge_paths(document, Paths::Visit)?;
                    return Ok(Some(Heard::Said(Box::new(message))));
                }
                ToHost::Drawn { .. } | ToHost::IsDrawn { .. } => {
                    unreachable!("it was taken before")
                }
                ToHost::Moves { document, .. } => {
                    self.judge(document, &message)?;
                    self.judge_paths(document, Paths::Visit)?;
                    return Ok(Some(Heard::Said(Box::new(message))));
                }
                // A visit is one path, which nobody ends for the memory that others wait with.
                ToHost::Resting {
                    document,
                    waits: Waits::Memory,
                    ..
                } => {
                    self.judge(document, &message)?;
                    self.judge_paths(document, Paths::All)?;
                    return Ok(Some(Heard::Said(Box::new(message))));
                }
                ToHost::Gap { document, .. }
                | ToHost::Threw { document, .. }
                | ToHost::Resting { document, .. } => {
                    self.judge(document, &message)?;
                    return Ok(Some(Heard::Said(Box::new(message))));
                }
            },
        };
        match half {
            Half::Asking(asking) if asking.is_whole() => {
                Ok(Some(Heard::Asked(Box::new(asking.whole()?))))
            }
            half => {
                self.half = Some(half);
                Ok(None)
            }
        }
    }

    /// The next part of what is longer than a message, behind these bytes of it.
    fn part(
        &mut self,
        document: Document,
        mut whole: Vec<u8>,
        message: &ToHost,
    ) -> Result<Option<Heard>, Broken> {
        let ToHost::Part { bytes, last, .. } = message else {
            unreachable!("only a Part is one");
        };
        whole.extend_from_slice(bytes);
        let first = whole.first().filter(|_| !bytes.is_empty());
        if first.is_none_or(|kind| whole.len() > Long::most(*kind)) {
            return Err(Broken::Order(document));
        }
        if !last {
            self.half = Some(Half::Long(document, whole));
            return Ok(None);
        }
        let long = Long::of(&whole).map_err(Broken::Bytes)?;
        let is_visits = matches!(long, Long::Did { .. });
        self.judge_paths(document, if is_visits { Paths::Visit } else { Paths::All })?;
        // What is told once and not kept.
        if is_visits || matches!(long, Long::Composed { .. }) {
            self.kept = self.kept.saturating_sub(whole.len());
        }
        let steps = match &long {
            Long::Finding { finding } => Some(&finding.steps),
            Long::Attacked { run, .. } => Some(&run.steps),
            _ => None,
        };
        let opens = |steps: &apiclient_messages::List<Step, 1024>| {
            steps.iter().any(|of| matches!(of, Step::Open { .. }))
        };
        if steps.is_some_and(|steps| !opens(steps)) {
            return Err(Broken::Attack(document));
        }
        if let Long::Did {
            did: Did::Posts { post },
            ..
        } = &long
        {
            if self.posted >= ROOM {
                return Err(Broken::Much);
            }
            self.posted += post.weighs();
        }
        self.judge_texts(document, &long)?;
        Ok(Some(Heard::Long(document, Box::new(long))))
    }

    /// The texts and the questions of a document are counted, and none is named that was not said.
    fn judge_texts(&mut self, document: Document, long: &Long) -> Result<(), Broken> {
        let texts = self.texts.entry(document).or_default();
        if let Long::Text { text } = long {
            if text.number as usize != texts.len() {
                return Err(Broken::Order(document));
            }
            let length = text.text.encode_utf16().count();
            texts.push(
                u32::try_from(length).expect("a text has fewer units than it may have bytes"),
            );
        }
        let stands = |of: &Words| {
            of.behind.as_ref().is_none_or(|behind| {
                let end = behind.at.checked_add(of.length);
                let whole = texts.get(behind.text as usize);
                end.is_some_and(|end| whole.is_some_and(|whole| end <= *whole))
            })
        };
        let questions = self.questions.entry(document).or_default();
        let record = long.record();
        let is_whole = |of: &Record| of.body.as_ref().is_none_or(Content::is_whole);
        if !record.is_none_or(is_whole) {
            return Err(Broken::Order(document));
        }
        let last = match long {
            Long::Record { record } => record.needs,
            Long::Composed { end, .. } => match end {
                Composed::Same { record, changed } => {
                    let runs = record.runs().len();
                    if changed.iter().any(|run| *run as usize >= runs) {
                        return Err(Broken::Order(document));
                    }
                    record.needs
                }
                Composed::Other { record } => record.needs,
                Composed::Left { question } => *question,
                Composed::Ended { .. } | Composed::Gone => None,
            },
            Long::Question { question } => {
                let names = question.of.iter().flat_map(|part| part.from.iter());
                let mut names = names.map(|place| place.source as usize);
                if question.number != *questions || names.any(|of| of >= question.sources.len()) {
                    return Err(Broken::Order(document));
                }
                question.before
            }
            _ => None,
        };
        if last.is_some_and(|last| last >= *questions) {
            return Err(Broken::Order(document));
        }
        *questions += u32::from(matches!(long, Long::Question { .. }));
        let all_stand = long.words().into_iter().all(stands);
        all_stand.then_some(()).ok_or(Broken::Order(document))
    }

    /// A frame comes at any time from the last bytes of the page's first document on, at rest as well: a person who scrolls sees more of it.
    fn judge_frame(&mut self, document: Document, frame: &Frame) -> Result<(), Broken> {
        match self.documents.get(&self.page(document)) {
            None => return Err(Broken::Unknown(document)),
            Some(State::Opening) => return Err(Broken::Order(document)),
            Some(State::Solving | State::Resting) => {}
        }
        self.judge_paths(document, Paths::Visit)?;
        let [last, shown] = self.frames.entry(document).or_default();
        let is_next = last.checked_add(1) == Some(frame.number);
        let is_in_time = frame.number.wrapping_sub(*shown) <= UNSHOWN;
        if !is_next || !is_in_time || !names_what_it_has(frame) {
            return Err(Broken::Frame(frame.number));
        }
        *last = frame.number;
        Ok(())
    }

    /// The page that a document is in, which is itself but for that of a frame.
    fn page(&self, document: Document) -> Document {
        self.pages.get(&document).copied().unwrap_or(document)
    }

    /// Whether it runs these paths of a document that it was given.
    fn judge_paths(&self, document: Document, paths: Paths) -> Result<(), Broken> {
        let is_its = self.paths.get(&self.page(document)) == Some(&paths);
        is_its.then_some(()).ok_or(Broken::Paths(document))
    }

    fn judge(&mut self, document: Document, message: &ToHost) -> Result<(), Broken> {
        let is_seen = matches!(message, ToHost::Gap { .. } | ToHost::IsDrawn { .. });
        if self.pickers.contains(&document) && !is_seen {
            return Err(Broken::Unknown(document));
        }
        // The document of a frame does not rest by itself.
        let page = match message {
            ToHost::Resting { .. } | ToHost::Moves { .. } => document,
            _ => self.page(document),
        };
        let state = self
            .documents
            .get_mut(&page)
            .ok_or(Broken::Unknown(document))?;
        match (*state, message) {
            // A page is painted at rest as well, and its picture may lack something; and an answer may come then to what the page gave up.
            (
                State::Resting,
                ToHost::Gap { .. }
                | ToHost::FrameGone { .. }
                | ToHost::FrameSized { .. }
                | ToHost::Moves { .. }
                | ToHost::IsDrawn { .. },
            ) => Ok(()),
            (State::Resting, _) | (State::Opening, ToHost::Resting { .. }) => {
                Err(Broken::Order(document))
            }
            (State::Solving, ToHost::Resting { inputs, .. }) => {
                let given = self.inputs.get(&document).copied().unwrap_or(0);
                if *inputs > given {
                    return Err(Broken::Order(document));
                }
                *state = State::Resting;
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::picture::{
        Area, Cut, Held, Layer, Number, Scroller, Sticky, Tile, Wanted,
    };
    use apiclient_messages::sockets::{Hears, Says};
    use apiclient_messages::streams::{Ends, Wants};
    use apiclient_messages::visit::{Owner, Size, Zoom};
    use apiclient_messages::windows::Navigable;
    use apiclient_messages::{
        Bytes, Cache, Client, Credentials, Destination, End, FrameOf, List, Mode, On, Policy,
        Redirect, Str, Waits, Way,
    };

    /// Document 1 has its bytes and is visited, and document 2 waits for more and is solved.
    fn conversation() -> Conversation {
        let mut conversation = Conversation::default();
        for number in [1, 2] {
            conversation.say(&ToRenderer::Commit {
                document: Document(number),
                paths: if number == 1 {
                    Paths::Visit
                } else {
                    Paths::All
                },
                work: 1,
                memory: u64::MAX,
            });
            conversation.say(&ToRenderer::Opens {
                document: Document(number),
                bytes: Bytes::new(*b"a").unwrap(),
                last: number == 1,
            });
        }
        conversation.say(&ToRenderer::Body {
            document: Document(1),
            at: 0,
            bytes: Bytes::new(*b"<p>").unwrap(),
            last: false,
            length: 0,
        });
        conversation
    }

    #[test]
    fn a_document_beside_another_is_in_its_page() {
        let mut conversation = conversation();
        conversation.say(&ToRenderer::Joins {
            document: Document(3),
            page: Document(1),
            window: Navigable(Navigable::OTHERS),
        });
        for last in [false, true] {
            conversation.say(&ToRenderer::Opens {
                document: Document(3),
                bytes: Bytes::new(*b"a").unwrap(),
                last,
            });
        }
        conversation.say(&ToRenderer::Body {
            document: Document(3),
            at: 0,
            bytes: Bytes::new(*b"<p>").unwrap(),
            last: true,
            length: 0,
        });
        conversation.say(&ToRenderer::Input {
            document: Document(3),
            at: 1,
            input: Input::Retires,
        });
        let mut hears = |message| conversation.hear(&frame(&message)).1;
        assert_eq!(hears(ask(3, 1, 0, None)), Ok(()));
        let rests = |document, inputs| ToHost::Resting {
            document: Document(document),
            waits: Waits::Nothing,
            at: 0,
            inputs,
            is_awaited: false,
            memory: 0,
            done: 0,
            again: 0,
        };
        assert_eq!(hears(rests(1, 1)), Ok(()));
        // It rests with that one, and never by itself.
        assert_eq!(hears(rests(3, 0)), Err(Broken::Unknown(Document(3))));
    }

    #[test]
    fn a_picker_is_seen_and_says_nothing() {
        let mut conversation = conversation();
        conversation.say(&ToRenderer::Picker {
            document: Document(3),
            page: Document(1),
            at: 0,
            picker: 1,
            size: Size {
                width: 1,
                height: 1,
            },
        });
        let mut hears = |message| conversation.hear(&frame(&message)).1;
        let drawn = ToHost::IsDrawn {
            document: Document(3),
            number: 0,
            frame: 0,
        };
        assert_eq!(hears(drawn), Ok(()));
        assert_eq!(hears(ask(3, 1, 0, None)), Err(Broken::Unknown(Document(3))));
    }

    /// Two threads of a renderer speak, and each says whole messages.
    #[test]
    fn what_the_drawing_thread_says_stands_anywhere() {
        let drawn = ToHost::IsDrawn {
            document: Document(1),
            number: 1,
            frame: 0,
        };
        let messages = [ask(1, 1, 1, Some(3)), header(1, 0), bytes(1, b"abc")];
        for at in 0..=messages.len() {
            let mut conversation = conversation();
            let mut said = messages.to_vec();
            said.insert(at, drawn.clone());
            let all: Vec<u8> = said.iter().flat_map(frame).collect();
            let (heard, result) = conversation.hear(&all);
            assert_eq!((heard.len(), result), (2, Ok(())), "before {at}");
        }
    }

    fn ask(document: u32, request: u32, headers: u32, bytes: Option<u32>) -> ToHost {
        ToHost::Ask {
            document: Document(document),
            client: Client::Itself,
            request: Request(request),
            way: Way {
                forced: false,
                pinned: document == 2,
            },
            at: 0,
            method: Str::new("PUT").unwrap(),
            address: Str::new("https://a.test/x").unwrap(),
            mode: Mode::Cors,
            credentials: Credentials::Omit,
            cache: Cache::Default,
            redirect: Redirect::Follow,
            destination: Destination::None,
            by: None,
            policy: Policy::Unstated,
            referrer: None,
            is_prefetch: false,
            keepalive: false,
            frame: None,
            integrity: Str::new("").unwrap(),
            guards: 0,
            headers,
            bytes,
            wants: Wants::Whole,
        }
    }

    fn frame_goes(document: u32, request: u32) -> ToHost {
        let ToHost::Ask {
            document,
            client,
            request,
            way,
            at,
            method,
            address,
            credentials,
            cache,
            redirect,
            is_prefetch,
            keepalive,
            integrity,
            guards,
            headers,
            bytes,
            wants,
            ..
        } = ask(document, request, 0, None)
        else {
            unreachable!("it is one");
        };
        ToHost::Ask {
            document,
            client,
            request,
            way,
            at,
            method,
            address,
            mode: Mode::Navigate,
            credentials,
            cache,
            redirect,
            destination: Destination::Frame,
            by: None,
            policy: Policy::Unstated,
            referrer: None,
            is_prefetch,
            keepalive,
            frame: Some(FrameOf {
                window: apiclient_messages::windows::Navigable(1),
                name: Str::new("").unwrap(),
                sandbox: 0,
                allow: Str::new("").unwrap(),
                allows_full_screen: false,
                declared: Str::new("").unwrap(),
                replaces: true,
                goes: 0,
            }),
            integrity,
            guards,
            headers,
            bytes,
            wants,
        }
    }

    /// The same by the number of a `FrameGoes`, with this address.
    fn frame_goes_by(goes: u32, to: &str) -> ToHost {
        let mut message = frame_goes(1, 1);
        if let ToHost::Ask { address, frame, .. } = &mut message {
            *address = Str::new(to).unwrap();
            frame.as_mut().expect("a frame's").goes = goes;
        }
        message
    }

    fn header(request: u32, value: usize) -> ToHost {
        ToHost::AskHeader {
            request: Request(request),
            name: Str::new("x-a").unwrap(),
            value: Bytes::new(vec![b'a'; value]).unwrap(),
        }
    }

    fn bytes(request: u32, bytes: &[u8]) -> ToHost {
        ToHost::AskBytes {
            request: Request(request),
            bytes: Bytes::new(bytes).unwrap(),
        }
    }

    fn gap(document: u32) -> ToHost {
        ToHost::Gap {
            document: Document(document),
            what: Str::new("a").unwrap(),
            on: On::Page,
        }
    }

    fn threw(document: u32) -> ToHost {
        ToHost::Threw {
            document: Document(document),
            what: Str::new("a").unwrap(),
            on: On::Page,
        }
    }

    /// A frame with a box that scrolls in one that sticks to it.
    fn circles() -> ToHost {
        let mut said = drawn(1, 1, 0);
        let ToHost::Drawn { frame, .. } = &mut said else {
            unreachable!("it was just made");
        };
        let area = Area {
            left: 0,
            top: 0,
            right: 1,
            bottom: 1,
        };
        let scroller = Scroller {
            number: 0,
            on: Ground::Sticky { at: 0 },
            port: area.clone(),
            cut: Cut {
                area,
                corners: [Number(0.0); 4],
            },
            width: 1,
            height: 1,
            left: 0,
            top: 0,
        };
        let held = Held {
            end: None,
            start: None,
        };
        let sticky = Sticky {
            on: Ground::Scroller { at: 0 },
            across: held.clone(),
            down: held,
        };
        frame.scrollers = List::new(vec![scroller]).expect("one");
        frame.stickies = List::new(vec![sticky]).expect("one");
        said
    }

    /// A frame with a bar that has more pixels than its place.
    fn long_bar() -> ToHost {
        let mut said = drawn(1, 1, 0);
        let ToHost::Drawn { frame, .. } = &mut said else {
            unreachable!("it was just made");
        };
        let part = Bar {
            is_down: true,
            left: 0,
            top: 0,
            wide: u32::MAX,
            goes: 0,
            first: u32::MAX,
            lines: u32::MAX,
        };
        frame.bars = Some(Bars {
            place: 0,
            parts: List::new(vec![part]).expect("one"),
        });
        said
    }

    fn drawn(document: u32, number: u32, place: u32) -> ToHost {
        let tile = Tile {
            place,
            column: 0,
            row: 0,
            layer: 0,
        };
        let layer = Layer {
            on: Ground::Page,
            opacity: Number(1.0),
        };
        let frame = Frame {
            number,
            at: 0,
            width: 1,
            height: 1,
            left: 0,
            top: 0,
            wheels: 0,
            across: 0,
            down: 0,
            holds: List::new(Vec::new()).expect("it is short"),
            ground: 0,
            thumb: 0,
            track: 0,
            bars: None,
            scrollers: List::new(Vec::new()).expect("none"),
            stickies: List::new(Vec::new()).expect("none"),
            layers: List::new(vec![layer]).expect("one"),
            tiles: List::new(vec![tile]).unwrap(),
            backdrops: List::new(Vec::new()).unwrap(),
            embeds: List::new(Vec::new()).unwrap(),
            groups: List::new(Vec::new()).unwrap(),
            map: None,
            writes: None,
            lines: List::new(Vec::new()).expect("none"),
            letters: List::new(Vec::new()).expect("none"),
        };
        ToHost::Drawn {
            document: Document(document),
            frame,
        }
    }

    fn resting(document: u32) -> ToHost {
        ToHost::Resting {
            document: Document(document),
            waits: Waits::Nothing,
            at: 0,
            inputs: 0,
            is_awaited: false,
            memory: 0,
            done: 0,
            again: 0,
        }
    }

    fn moves(document: u32) -> ToHost {
        let document = Document(document);
        ToHost::Moves { document, at: 0 }
    }

    /// A visit says at work and at rest that something of it moves.
    #[test]
    fn a_page_at_rest_moves() {
        let said = [moves(1), resting(1), moves(1)];
        let (heard, result) = hear(&said);
        assert_eq!((heard.len(), result), (3, Ok(())));
    }

    /// What is heard of these messages, however the stream is cut.
    fn hear(messages: &[ToHost]) -> (Vec<Heard>, Result<(), Broken>) {
        let stream: Vec<u8> = messages.iter().flat_map(frame).collect();
        let whole = conversation().hear(&stream);
        for cut in [1, 7, 1000] {
            let mut conversation = conversation();
            let mut heard = Vec::new();
            let mut result = Ok(());
            for piece in stream.chunks(cut) {
                let (said, broken) = conversation.hear(piece);
                heard.extend(said);
                result = broken;
                if result.is_err() {
                    break;
                }
            }
            assert_eq!((heard, result), whole, "cut every {cut}");
        }
        whole
    }

    #[test]
    fn a_request_is_heard_whole() {
        let messages = [
            gap(1),
            ask(1, 1, 2, Some(5)),
            header(1, 1),
            header(1, 0),
            bytes(1, b"abc"),
            bytes(1, b"de"),
            ask(2, 2, 0, None),
            ask(2, 3, 0, Some(0)),
            gap(2),
        ];
        let (heard, result) = hear(&messages);
        assert_eq!(result, Ok(()));
        let [Heard::Said(_), first, second, third, Heard::Said(_)] = &heard[..] else {
            panic!("{heard:?}");
        };
        let asked = |heard: &Heard| match heard {
            Heard::Asked(asked) => (**asked).clone(),
            heard => panic!("{heard:?}"),
        };
        let (first, second, third) = (asked(first), asked(second), asked(third));
        assert_eq!((first.document, first.request), (Document(1), Request(1)));
        assert_eq!(first.body, Some(b"abcde".to_vec()));
        let one = |value: &[u8]| ("x-a".to_owned(), value.to_vec());
        assert_eq!(first.headers, [one(b"a"), one(b"")]);
        assert!(!first.way.pinned && !first.way.forced);
        assert_eq!((second.document, second.body), (Document(2), None));
        assert_eq!(third.body, Some(Vec::new()));
    }

    /// A page is painted at rest, and while it says something in parts.
    #[test]
    fn a_frame_comes_at_any_time() {
        let messages = [
            ask(1, 1, 1, None),
            drawn(1, 1, 0),
            header(1, 1),
            resting(1),
            drawn(1, 2, TILES as u32 - 1),
            gap(1),
        ];
        let (heard, result) = hear(&messages);
        assert_eq!((heard.len(), result), (5, Ok(())));
        let mut conversation = conversation();
        let said = |number| frame(&drawn(1, number, 0));
        assert_eq!(conversation.hear(&[said(1), said(2)].concat()).1, Ok(()));
        let all = Area {
            left: 0,
            top: 0,
            right: 1,
            bottom: 1,
        };
        conversation.say(&ToRenderer::Shown {
            document: Document(1),
            frame: 1,
            wants: Wanted {
                seen: all.clone(),
                all,
                scrollers: List::new(Vec::new()).expect("none"),
                map: None,
            },
        });
        assert_eq!(conversation.hear(&said(3)).1, Ok(()));
        assert_eq!(conversation.hear(&said(4)).1, Err(Broken::Frame(4)));
    }

    /// What is told of an answer in pieces is taken once, and one that its page gives up may have ended meanwhile.
    #[test]
    fn an_answer_in_pieces_is_taken_and_given_up() {
        let request = Request(1);
        let begun = || {
            let mut conversation = conversation();
            let asked = conversation.hear(&frame(&ask(1, 1, 0, None)));
            assert_eq!((asked.0.len(), asked.1), (1, Ok(())));
            for comes in [
                Comes::Head,
                Comes::Bytes {
                    bytes: Bytes::new(vec![0; 10]).unwrap(),
                },
            ] {
                conversation.say(&ToRenderer::Stream {
                    request,
                    took: 0,
                    comes,
                });
            }
            conversation
        };
        let taken = |bytes| frame(&ToHost::Taken { request, bytes });
        let wrong = Err(Broken::Request(request));
        let mut stream = begun();
        assert_eq!(stream.hear(&taken(4)).0.len(), 1);
        assert_eq!(stream.hear(&taken(7)).1, wrong);
        let mut stream = begun();
        let cancel = frame(&ToHost::Cancel { request });
        assert_eq!(stream.hear(&cancel).0.len(), 1);
        stream.say(&ToRenderer::Stream {
            request,
            took: 0,
            comes: Comes::Ends {
                how: Ends::Failed,
                length: 0,
            },
        });
        assert_eq!(
            stream.hear(&[cancel, taken(6)].concat()),
            (Vec::new(), Ok(()))
        );
        let request = Request(2);
        let cancel = frame(&ToHost::Cancel { request });
        assert_eq!(stream.hear(&cancel).1, Err(Broken::Request(request)));
    }

    /// A page has room for its messages, says nothing to a socket that is not open, and is let speak to one that ended meanwhile.
    #[test]
    fn a_socket_is_spoken_on_within_its_room() {
        let opens = |document| match ask(document, document, 0, None) {
            ToHost::Ask {
                document,
                client,
                request,
                way,
                at,
                method,
                address,
                credentials,
                cache,
                redirect,
                by,
                policy,
                is_prefetch,
                keepalive,
                frame,
                integrity,
                guards,
                headers,
                bytes,
                wants,
                ..
            } => ToHost::Ask {
                document,
                client,
                request,
                way,
                at,
                method,
                address,
                mode: Mode::WebSocket,
                credentials,
                cache,
                redirect,
                destination: Destination::Socket,
                by,
                policy,
                referrer: None,
                is_prefetch,
                keepalive,
                frame,
                integrity,
                guards,
                headers,
                bytes,
                wants,
            },
            _ => unreachable!("it is one"),
        };
        let says = |request, says| ToHost::Socket {
            request: Request(request),
            says,
        };
        let piece = |request, count| {
            let piece = Says::Piece {
                is_text: false,
                bytes: Bytes::new(vec![0; count]).unwrap(),
                last: true,
            };
            says(request, piece)
        };
        let begun = || {
            let mut conversation = conversation();
            let asked = [frame(&opens(1)), frame(&opens(2))].concat();
            assert_eq!(conversation.hear(&asked).1, Ok(()));
            conversation
        };
        let hears = |hears| ToRenderer::Socket {
            request: Request(1),
            took: 0,
            hears,
        };
        let opened = || {
            hears(Hears::Opened {
                protocol: Str::new("").unwrap(),
                extensions: Str::new("").unwrap(),
            })
        };
        let wrong = Err(Broken::Request(Request(1)));
        assert_eq!(begun().hear(&frame(&piece(1, 1))).1, wrong);
        let other = begun().hear(&frame(&says(2, Says::Drops))).1;
        assert_eq!(other, Err(Broken::Paths(Document(2))));
        let mut socket = begun();
        socket.say(&opened());
        for _ in 0..2 {
            assert_eq!(socket.hear(&frame(&piece(1, 48 * 1024))).0.len(), 1);
        }
        socket.say(&hears(Hears::Read { bytes: 48 * 1024 }));
        assert_eq!(socket.hear(&frame(&piece(1, 48 * 1024))).1, Ok(()));
        assert_eq!(socket.hear(&frame(&piece(1, 48 * 1024))).1, wrong);
        let mut socket = begun();
        socket.say(&opened());
        socket.say(&hears(Hears::Failed));
        let late = [frame(&piece(1, 9)), frame(&says(1, Says::Drops))].concat();
        assert_eq!(socket.hear(&late), (Vec::new(), Ok(())));
    }

    /// Only where the zone has the address itself does a renderer say none.
    #[test]
    fn a_request_has_an_address_or_the_number_of_one() {
        let hears = |goes, to| hear(&[frame_goes_by(goes, to)]).1;
        assert_eq!(hears(7, ""), Ok(()));
        assert_eq!(hears(0, "http://a.test/"), Ok(()));
        for to in ["", "nowhere"] {
            assert_eq!(hears(0, to), Err(Broken::Request(Request(1))), "{to}");
        }
    }

    #[test]
    fn what_a_renderer_may_not_say_breaks_the_conversation() {
        let request = |number| Broken::Request(Request(number));
        let most = Request::BODY as u32;
        let largest = ToRenderer::HEADER_VALUE;
        let mut headers = vec![ask(1, 1, 99, None)];
        headers.extend(vec![header(1, largest); Request::HEADERS / largest + 1]);
        for (messages, expected) in [
            (vec![gap(3)], Broken::Unknown(Document(3))),
            (vec![ask(3, 1, 0, None)], Broken::Unknown(Document(3))),
            (vec![resting(2)], Broken::Order(Document(2))),
            (
                vec![ToHost::Resting {
                    document: Document(1),
                    waits: Waits::Nothing,
                    at: 0,
                    inputs: 1,
                    is_awaited: false,
                    memory: 0,
                    done: 0,
                    again: 0,
                }],
                Broken::Order(Document(1)),
            ),
            (vec![resting(1), threw(1)], Broken::Order(Document(1))),
            (
                vec![ToHost::Resting {
                    document: Document(1),
                    waits: Waits::Memory,
                    at: 0,
                    inputs: 0,
                    is_awaited: false,
                    memory: 0,
                    done: 0,
                    again: 0,
                }],
                Broken::Paths(Document(1)),
            ),
            (vec![moves(2)], Broken::Paths(Document(2))),
            (vec![moves(3)], Broken::Unknown(Document(3))),
            // A frame has the next number and a place that there is, and two wait at most.
            (vec![drawn(3, 1, 0)], Broken::Unknown(Document(3))),
            (vec![drawn(2, 1, 0)], Broken::Order(Document(2))),
            (vec![drawn(1, 0, 0)], Broken::Frame(0)),
            (vec![drawn(1, 2, 0)], Broken::Frame(2)),
            (vec![drawn(1, 1, TILES as u32)], Broken::Frame(1)),
            // No two of its grounds are on each other.
            (vec![circles()], Broken::Frame(1)),
            (vec![long_bar()], Broken::Frame(1)),
            (
                vec![drawn(1, 1, 0), drawn(1, 2, 0), drawn(1, 3, 0)],
                Broken::Frame(3),
            ),
            (
                vec![resting(1), ask(1, 1, 0, None)],
                Broken::Order(Document(1)),
            ),
            // No number is given twice, and none is 0.
            (vec![ask(1, 0, 0, None)], request(0)),
            (vec![ask(1, 2, 0, None)], request(2)),
            (vec![ask(1, 1, 0, None), ask(1, 1, 0, None)], request(1)),
            (vec![ask(1, 1, 0, None), ask(2, 3, 0, None)], request(3)),
            // Nothing comes between the parts of one, and each in its order.
            (vec![ask(1, 1, 1, None), gap(1)], request(1)),
            (vec![ask(1, 1, 1, None), ask(1, 2, 0, None)], request(1)),
            (vec![ask(1, 1, 1, None), header(2, 1)], request(1)),
            (vec![ask(1, 1, 1, Some(1)), bytes(1, b"a")], request(1)),
            (vec![ask(1, 1, 0, Some(1)), header(1, 1)], request(1)),
            (vec![header(1, 1)], request(1)),
            (vec![bytes(1, b"a")], request(1)),
            // No more than was stated, and no more than there may be.
            (vec![ask(1, 1, 0, Some(2)), bytes(1, b"abc")], request(1)),
            (vec![ask(1, 1, 0, Some(2)), bytes(1, b"")], request(1)),
            (vec![ask(1, 1, 0, Some(most + 1))], request(1)),
            (headers, request(1)),
        ] {
            let (_, result) = hear(&messages);
            assert_eq!(result, Err(expected), "{messages:?}");
        }
        let mut conversation = conversation();
        let half = frame(&ask(1, 1, 0, Some(2)));
        assert_eq!(conversation.hear(&half), (Vec::new(), Ok(())));
        assert_eq!(conversation.closed(), Err(Broken::Cut));
    }

    /// A question has a number of its own, and a file is asked for once, by who was given it.
    #[test]
    fn fonts_are_asked_for_in_their_order() {
        use apiclient_messages::fonts::{Font, Look, Question, Slant};
        let ask = |ask| ToHost::AskFace {
            ask,
            question: Question::Character {
                character: 0x4E00,
                language: Str::new("").unwrap(),
            },
        };
        let file = |file| ToHost::AskFont { file: File(file) };
        let font = Font {
            file: File(4),
            instance: 0,
            look: Look {
                weight: 400,
                width: 5,
                slant: Slant::Upright,
            },
        };
        let hear = |conversation: &mut Conversation, message| conversation.hear(&frame(&message)).1;
        let mut conversation = conversation();
        assert_eq!(hear(&mut conversation, ask(2)), Ok(()));
        assert_eq!(hear(&mut conversation, file(4)), Err(Broken::Font(4)));
        conversation.say(&ToRenderer::Face {
            ask: 2,
            font: Some(font),
        });
        assert_eq!(hear(&mut conversation, file(4)), Ok(()));
        assert_eq!(hear(&mut conversation, file(4)), Err(Broken::Font(4)));
        conversation.say(&ToRenderer::FontBytes {
            file: File(4),
            bytes: None,
        });
        assert_eq!(hear(&mut conversation, ask(2)), Err(Broken::Font(2)));
    }

    fn ended(request: u32) -> ToRenderer {
        ToRenderer::Ended {
            request: Request(request),
            end: End::Whole,
            took: 0,
        }
    }

    #[test]
    fn a_request_is_answered_once() {
        let mut conversation = conversation();
        let (heard, _) = conversation.hear(&frame(&ask(1, 1, 0, None)));
        assert_eq!(heard.len(), 1);
        conversation.say(&ended(1));
        let again = std::panic::AssertUnwindSafe(|| conversation.say(&ended(1)));
        assert!(std::panic::catch_unwind(again).is_err());
    }

    /// The script that a worker begins with is a document to the zone, and what a module among these imports is none.
    #[test]
    fn a_worker_is_a_document_of_its_page() {
        let is = |request| ToRenderer::FrameIs {
            request: Request(request),
            document: Document(3),
            referrer: Str::new("").expect("it is short"),
        };
        let asks = |request, is| {
            let mut message = ask(1, request, 0, None);
            if let ToHost::Ask {
                destination, mode, ..
            } = &mut message
            {
                (*destination, *mode) = (Destination::Worker, is);
            }
            frame(&message)
        };
        let mut conversation = conversation();
        assert_eq!(conversation.hear(&asks(1, Mode::Cors)).1, Ok(()));
        conversation.say(&ended(1));
        assert_eq!(conversation.hear(&asks(2, Mode::SameOrigin)).1, Ok(()));
        conversation.say(&is(2));
        conversation.say(&ended(2));
        let mut hear = |message| conversation.hear(&frame(&message)).1;
        assert_eq!(hear(gap(3)), Ok(()));
        assert_eq!(hear(ask(3, 3, 0, None)), Ok(()));
    }

    /// The document of a frame is spoken of once all of it came, by the paths and the state of its page.
    #[test]
    fn a_document_of_a_frame_is_one_of_its_page() {
        let mut conversation = conversation();
        let hear = |conversation: &mut Conversation, message| conversation.hear(&frame(&message)).1;
        let is = ToRenderer::FrameIs {
            request: Request(1),
            document: Document(3),
            referrer: Str::new("").expect("it is short"),
        };
        assert_eq!(hear(&mut conversation, frame_goes(1, 1)), Ok(()));
        conversation.say(&is);
        assert_eq!(
            hear(&mut conversation, gap(3)),
            Err(Broken::Unknown(Document(3)))
        );
        conversation.say(&ended(1));
        for message in [gap(3), frame_goes(3, 2), resting(1)] {
            assert_eq!(hear(&mut conversation, message), Ok(()));
        }
        assert_eq!(
            hear(&mut conversation, threw(3)),
            Err(Broken::Order(Document(3)))
        );
        assert_eq!(
            hear(&mut conversation, resting(3)),
            Err(Broken::Unknown(Document(3)))
        );
    }

    /// What a frame shows from another renderer is named by who asked for it, until no frame shows it.
    #[test]
    fn a_far_document_is_named_by_its_request() {
        let mut conversation = conversation();
        let hear = |conversation: &mut Conversation, message| conversation.hear(&frame(&message)).1;
        let gone = |document, request| ToHost::FrameGone {
            document: Document(document),
            request: Request(request),
        };
        let sized = |document, request| ToHost::FrameSized {
            document: Document(document),
            request: Request(request),
            size: Size {
                width: 300,
                height: 150,
            },
            zoom: Zoom::ONE,
            owner: Owner::NONE,
        };
        let wrong = |request| Err(Broken::Request(Request(request)));
        assert_eq!(hear(&mut conversation, frame_goes(1, 1)), Ok(()));
        for early in [gone(1, 1), sized(1, 1)] {
            assert_eq!(hear(&mut conversation, early), wrong(1));
        }
        conversation.say(&ToRenderer::Ended {
            request: Request(1),
            end: End::Elsewhere,
            took: 0,
        });
        // The other document is one of all paths.
        assert_eq!(
            hear(&mut conversation, gone(2, 1)),
            Err(Broken::Paths(Document(2)))
        );
        let mut conversation = self::conversation();
        assert_eq!(hear(&mut conversation, frame_goes(1, 1)), Ok(()));
        conversation.say(&ToRenderer::Ended {
            request: Request(1),
            end: End::Elsewhere,
            took: 0,
        });
        // As often as its container grows, at rest as well.
        for message in [sized(1, 1), resting(1), sized(1, 1), gone(1, 1)] {
            assert_eq!(hear(&mut conversation, message), Ok(()));
        }
        conversation.say(&ToRenderer::FrameLoaded {
            request: Request(1),
            took: 5,
        });
        for late in [gone(1, 1), sized(1, 1)] {
            assert_eq!(hear(&mut conversation, late), wrong(1));
        }
    }

    /// The messages of an answer: what no message holds has failed, and is never cut.
    #[test]
    fn an_answer_is_whole_or_none() {
        use crate::requests::{Answer, Reply, messages};
        let reply = |header: usize, body: usize| {
            Answer::Reply(Reply {
                address: "https://a.test/x".to_owned(),
                redirected: false,
                filter: apiclient_messages::Filter::Basic,
                status: 200,
                status_text: Vec::new(),
                headers: vec![("x-a".to_owned(), vec![b'a'; header])],
                body: vec![b'b'; body],
                violates: vec![2],
                referrer: String::new(),
                load: Box::new(apiclient_messages::timing::Load::none()),
                served: None,
            })
        };
        let end = |messages: &[ToRenderer]| match messages.last() {
            Some(ToRenderer::Ended { end, took: 3, .. }) => end.clone(),
            last => panic!("{last:?}"),
        };
        let whole = messages(Request(1), reply(1, 2 * ToRenderer::BODY + 1), 3);
        assert_eq!((whole.len(), end(&whole)), (8, End::Whole));
        let long = messages(Request(1), reply(ToRenderer::HEADER_VALUE + 1, 1), 3);
        assert_eq!((long.len(), end(&long)), (1, End::Failed));
        assert_eq!(end(&messages(Request(1), Answer::Failed, 3)), End::Failed);
        assert_eq!(end(&messages(Request(1), Answer::Unsent, 3)), End::Unsent);
    }
}
