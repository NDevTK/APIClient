//! The zone's side of a renderer process (docs/renderer-design.md §12). Nothing here waits for a renderer: what it says comes through
//! the zone's pump like every other peer's bytes, and a renderer that says what it must not is ended.
#![forbid(unsafe_code)]

mod conversation;
mod requests;
mod sockets;
mod unread;

pub use conversation::{Broken, Conversation, Heard};
use requests::is_first_of_worker;
pub use requests::{Answer, Asked, Comes, Reply};

use apiclient_messages::films::Film;
use apiclient_messages::fonts::{File, Shared};
use apiclient_messages::picture::MEMORY;
use apiclient_messages::records::{Compose, Long};
use apiclient_messages::visit::{Clip, Content, Goes, Input, Opens, Size, Stores, Window};
use apiclient_messages::windows::{Navigable, Posted, Proposed};
use apiclient_messages::{Bytes, Document, Paths, Request, Str, ToHost, ToRenderer, frame};
use apiclient_sandbox::pump::{Peer, PeerEvent, Pump};
use apiclient_sandbox::read_only::ReadOnlyMemory;
use apiclient_sandbox::region::Region;
use apiclient_sandbox::socket::HandOff;
use apiclient_sandbox::{END_GRACE, Exit, Priority, Refused, Role, Sandboxed, Spec, channel};
use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use unread::{Reads, Unread};

/// What came of a renderer's event.
#[derive(Clone, PartialEq, Eq, Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "the largest is a frame, which is moved to where it stays at once"
)]
pub enum Event {
    /// Each names a document that this renderer was given and that was not at rest, but for a gap and a frame.
    Said(ToHost),
    /// A page asks for something: [`Renderer::answer`] is owed.
    Asked(Box<Asked>),
    Long(Document, Box<Long>),
    /// It said what it must not. It is being ended, and nothing more that it says is read.
    Broke(Broken),
    Ended(Exit),
}

pub struct Renderer {
    peer: Peer,
    conversation: Conversation,
    unread: Unread,
    /// It does not read what it is sent.
    is_deaf: bool,
    /// Nobody waits for it any more, which its next event says.
    is_given_up: bool,
    is_broken: bool,
    /// The greatest number that a document has here.
    last: u32,
    paths: Paths,
    memory: Option<Arc<Region>>,
    /// The machine's fonts that it has, each once in memory as long as any renderer has it.
    fonts: Vec<Arc<ReadOnlyMemory>>,
}

impl Renderer {
    /// Starts `program`, which is the renderer, with these arguments behind its name, for these paths of its documents. The one for the
    /// visit has what the person waits for, and memory to draw in.
    pub fn start(
        pump: &Pump,
        program: &Path,
        args: &[&OsStr],
        paths: Paths,
    ) -> Result<Renderer, Refused> {
        let (priority, memory) = match paths {
            Paths::Visit => (Priority::UserBlocking, Some(Region::new(MEMORY))),
            Paths::All => (Priority::BestEffort, None),
        };
        let (ours, theirs) = channel();
        let args: Vec<_> = [program.as_os_str()]
            .into_iter()
            .chain(args.iter().copied())
            .collect();
        let child = Sandboxed::spawn(Spec {
            role: Role::Renderer,
            program,
            args: &args,
            env: &[],
            read: &[],
            channel: theirs,
            region: memory.as_ref(),
            priority,
        })?;
        Ok(Renderer {
            peer: pump.add(child, ours),
            conversation: Conversation::default(),
            unread: Unread::default(),
            is_deaf: false,
            is_given_up: false,
            is_broken: false,
            last: 0,
            paths,
            memory: memory.map(Arc::new),
            fonts: Vec::new(),
        })
    }

    /// The processes of its sandbox, by the system's numbers.
    pub fn pids(&self) -> Vec<u32> {
        self.peer.pids()
    }

    /// Where it draws its pages. What a frame names there stays until a later one is said to be shown, or the renderer spoils its own.
    pub fn memory(&self) -> &Arc<Region> {
        let memory = self.memory.as_ref();
        memory.expect("the renderer of a visit draws")
    }

    /// The peer's id, by which the pump names it in what it reports.
    pub fn id(&self) -> u64 {
        self.peer.id()
    }

    pub fn say(&mut self, message: &ToRenderer) {
        self.says(message, None);
    }

    /// Says it, with what goes beside it.
    fn says(&mut self, message: &ToRenderer, beside: Option<HandOff>) {
        self.conversation.say(message);
        if self.is_broken {
            return;
        }
        let bytes = frame(message);
        let size = bytes.len();
        match beside {
            Some(beside) => self.peer.send_handing(bytes, beside),
            None => self.peer.send(bytes),
        }
        self.unread.adds(message, size, Instant::now());
        self.unread();
    }

    /// How many messages to it the channel has not taken whole. One that lets too much stand is ended.
    pub fn unread(&mut self) -> usize {
        let left = self.peer.unsent();
        if !self.is_broken {
            let reads = self.unread.reads(left, Instant::now());
            self.is_deaf = reads != Reads::Well;
            if reads == Reads::TooLittle {
                self.gives_up();
            }
        }
        left
    }

    /// Whether it reads nothing for long, though there is much. Who has it waits for it or gives it up.
    pub fn is_deaf(&mut self) -> bool {
        if self.is_deaf {
            self.unread();
        }
        self.is_deaf
    }

    /// It is waited for as long once more.
    pub fn waits(&mut self) {
        self.unread.waits();
        self.is_deaf = false;
    }

    /// It is ended, since it does not answer.
    pub fn gives_up(&mut self) {
        if !self.is_broken {
            (self.is_given_up, self.is_broken) = (true, true);
            self.peer.end(Duration::ZERO);
        }
    }

    /// Gives it a document whole, with what that finds, to run for as much work within so many bytes of memory.
    pub fn open(&mut self, document: Document, (work, memory): (u32, u64), opens: &Opens) {
        self.last = self.last.max(document.0);
        self.say(&ToRenderer::Commit {
            document,
            paths: self.paths.clone(),
            work,
            memory,
        });
        self.finds(document, opens);
    }

    /// Gives it a document that stands beside this one, in the window of this number, with what that finds. Its number.
    pub fn joins(&mut self, page: Document, window: Navigable, opens: &Opens) -> Document {
        self.last += 1;
        let document = Document(self.last);
        self.say(&ToRenderer::Joins {
            document,
            page,
            window,
        });
        self.finds(document, opens);
        document
    }

    /// Has it show the picker of this number, which this page said, in a window of this size. The number of its document.
    pub fn shows_picker(&mut self, page: Document, at: u32, picker: u32, size: Size) -> Document {
        self.last += 1;
        let document = Document(self.last);
        self.say(&ToRenderer::Picker {
            document,
            page,
            at,
            picker,
            size,
        });
        document
    }

    /// The `about:blank` in the window that a document of the page opened has a number from now on, which this is: see `Input::Stands`.
    pub fn stands(
        &mut self,
        page: Document,
        at: u32,
        window: Navigable,
        sizes: Window,
    ) -> Document {
        self.last += 1;
        let document = Document(self.last);
        let input = Input::Stands {
            document,
            window,
            sizes,
        };
        self.say(&ToRenderer::Input {
            document: page,
            at,
            input,
        });
        document
    }

    fn finds(&mut self, document: Document, opens: &Opens) {
        self.pieces(&opens.bytes(), |bytes, last| ToRenderer::Opens {
            document,
            bytes,
            last,
        });
    }

    /// Gives a document the next of its bytes, which came so many milliseconds after its page began. `last`: nothing comes behind them,
    /// and all were so many before their codings.
    pub fn reads(&mut self, document: Document, at: u32, bytes: &[u8], last: Option<u64>) {
        if bytes.is_empty() && last.is_none() {
            return;
        }
        self.pieces(bytes, |bytes, is_end| ToRenderer::Body {
            document,
            at,
            bytes,
            last: last.is_some() && is_end,
            length: last.filter(|_| is_end).unwrap_or(0),
        });
    }

    /// Gives the bytes of a font file that it asked for, none of one that is there no more.
    pub fn font(&mut self, file: File, bytes: Option<Arc<ReadOnlyMemory>>) {
        let handed = bytes.map(|of| (self.peer.hand_memory(&of), of));
        let (beside, bytes) = match handed {
            None => (None, None),
            // Its process has ended, of which the pump tells.
            Some((Err(_), _)) => return,
            Some((Ok(beside), of)) => {
                let shared = Shared {
                    length: u32::try_from(of.len()).expect("a font, whose places have 32 bits"),
                    handle: Bytes::new(&beside.bytes[..]).expect("a handle has 8 bytes at most"),
                };
                self.fonts.push(of);
                (Some(beside), Some(shared))
            }
        };
        self.says(&ToRenderer::FontBytes { file, bytes }, beside);
    }

    /// Gives a canvas of a document what a film shows at a time, row by row, or nothing.
    pub fn film_picture(
        &mut self,
        (document, film): (Document, Film),
        (at, size): (u64, Size),
        pixels: Option<&[u8]>,
    ) {
        let memory = pixels.map(ReadOnlyMemory::of);
        let (beside, pixels) = match memory {
            Some(Ok(of)) => match self.peer.hand_memory(&of) {
                // Its process has ended, of which the pump tells.
                Err(_) => return,
                Ok(beside) => {
                    let shared = Shared {
                        length: u32::try_from(of.len()).expect("a picture of a few tiles"),
                        handle: Bytes::new(&beside.bytes[..])
                            .expect("a handle has 8 bytes at most"),
                    };
                    (Some(beside), Some(shared))
                }
            },
            Some(Err(why)) => {
                eprintln!("[host] no memory for the picture of a film: {why}");
                (None, None)
            }
            None => (None, None),
        };
        let message = ToRenderer::FilmPicture {
            document,
            film,
            at,
            size,
            pixels,
        };
        self.says(&message, beside);
    }

    /// Has a page of the browser's own hold this, so many milliseconds after it began.
    pub fn fill(&mut self, document: Document, at: u32, content: &Content) {
        self.pieces(&content.bytes(), |bytes, last| ToRenderer::Content {
            document,
            at,
            bytes,
            last,
        });
    }

    /// Brings a document a message of another renderer's.
    pub fn brings(&mut self, document: Document, at: u32, posted: &Posted) {
        self.pieces(&posted.bytes(), |bytes, last| ToRenderer::Posted {
            document,
            at,
            bytes,
            last,
        });
    }

    /// Brings a document, which has all paths, what a path of another solver's said.
    pub fn proposes(&mut self, document: Document, of: &Proposed) {
        self.pieces(&of.bytes(), |bytes, last| ToRenderer::Proposed {
            document,
            bytes,
            last,
        });
    }

    /// Has the page go on in its history, as the zone has it.
    pub fn goes(&mut self, document: Document, at: u32, goes: &Goes) {
        self.pieces(&goes.bytes(), |bytes, last| ToRenderer::Goes {
            document,
            at,
            bytes,
            last,
        });
    }

    /// Something is done to a document, so many milliseconds after its page began.
    pub fn input(&mut self, document: Document, at: u32, input: Input) {
        self.say(&ToRenderer::Input {
            document,
            at,
            input,
        });
    }

    /// Tells a document what its origin's stores have by another.
    pub fn stores(&mut self, document: Document, at: u32, stores: &Stores) {
        self.pieces(&stores.bytes(), |bytes, last| ToRenderer::Stores {
            document,
            at,
            bytes,
            last,
        });
    }

    /// Brings a document what the person pastes, or what it reads from the clipboard under a number.
    pub fn pastes(&mut self, document: Document, at: u32, read: Option<u32>, clip: &Clip) {
        self.pieces(&clip.bytes(), |bytes, last| ToRenderer::Pasted {
            document,
            at,
            read,
            bytes,
            last,
        });
    }

    /// Has the page's own code make a request of a record again.
    pub fn composes(&mut self, document: Document, compose: &Compose) {
        self.pieces(&compose.bytes(), |bytes, last| ToRenderer::Compose {
            document,
            bytes,
            last,
        });
    }

    /// Tells the solver of a document what its visit asked for or kept.
    pub fn sees(&mut self, document: Document, seen: &[u8]) {
        self.pieces(seen, |bytes, last| ToRenderer::Visited {
            document,
            bytes,
            last,
        });
    }

    /// Says bytes in as many messages as they take, one where there are none.
    fn pieces(
        &mut self,
        bytes: &[u8],
        message: impl Fn(Bytes<{ ToRenderer::BODY }>, bool) -> ToRenderer,
    ) {
        let mut pieces = bytes.chunks(ToRenderer::BODY).peekable();
        loop {
            let bytes = Bytes::new(pieces.next().unwrap_or_default());
            let last = pieces.peek().is_none();
            self.say(&message(bytes.expect("a chunk is no longer"), last));
            if last {
                return;
            }
        }
    }

    /// Answers a request of this renderer, which took so many milliseconds. The number of the document, where the answer is one, of a frame or a
    /// worker. HTML §7.4.2.2 has a frame keep the document that it has where the reply is a 204 or a 205, so there none comes.
    pub fn answer(&mut self, asked: &Asked, answer: Answer, took: u32) -> Option<Document> {
        let request = asked.request;
        let is_workers = is_first_of_worker(&asked.destination, &asked.mode);
        let is_frames = asked.frame.is_some();
        let referrer = match &answer {
            Answer::Reply(reply) if is_workers || is_frames && !reply.stays() => {
                Some(Str::new(&reply.referrer[..]))
            }
            _ => None,
        };
        let is_apart = matches!(&answer, Answer::Reply(reply) if reply.is_apart);
        let document = referrer.map(|referrer| {
            self.last += 1;
            let document = Document(self.last);
            self.say(&ToRenderer::FrameIs {
                request,
                document,
                referrer: referrer.expect("Referrer Policy has none that is so long"),
                is_apart,
            });
            document
        });
        for message in requests::messages(request, answer, took) {
            self.say(&message);
        }
        document
    }

    /// Tells of an answer that is wanted as it comes.
    pub fn comes(&mut self, request: Request, comes: Comes, took: u32) {
        for message in comes.messages(request, took) {
            self.say(&message);
        }
    }

    /// What this event of its peer says.
    pub fn hear(&mut self, event: PeerEvent) -> Vec<Event> {
        let heard = match event {
            PeerEvent::Ended(exit) => {
                let broken = std::mem::take(&mut self.is_given_up).then_some(Broken::Silent);
                let broken = broken.map(Event::Broke).into_iter();
                return broken.chain([Event::Ended(exit)]).collect();
            }
            _ if self.is_broken => return Vec::new(),
            PeerEvent::Bytes(bytes) => self.conversation.hear(&bytes),
            PeerEvent::Closed => (Vec::new(), self.conversation.closed()),
        };
        let (said, broken) = heard;
        let said = said.into_iter().map(|heard| match heard {
            Heard::Said(message) => Event::Said(*message),
            Heard::Asked(asked) => Event::Asked(asked),
            Heard::Long(document, long) => Event::Long(document, long),
        });
        let mut events: Vec<_> = said.collect();
        if let Err(broken) = broken {
            self.is_broken = true;
            self.peer.end(Duration::ZERO);
            events.push(Event::Broke(broken));
        }
        events
    }

    /// Ends it at once: nobody wants anything more of it, and one that yields to the person's work would take long to end by itself.
    pub fn stop(&self) {
        self.peer.end(Duration::ZERO);
    }

    /// Lets it end by itself, for as long as the zone lets any process.
    pub fn end(&self) {
        self.peer.end(END_GRACE);
    }
}
