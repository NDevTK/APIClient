//! The messages, by who reads them. Every one names the document it is about, or a request that was made for one; none states an
//! origin, which the host takes from its own record of the document.

use crate::field::choice;
use crate::films::{self, Film, Times};
use crate::fonts::{File, Font, Question, Shared as SharedFont};
use crate::picture::{Frame, Wanted};
use crate::requests::{
    AddressSpace, Cache, Client, Credentials, Destination, End, Filter, FrameOf, Mode, Policy,
    Redirect, Request, Way,
};
use crate::sockets::{Hears, Says};
use crate::streams::{Comes, Wants};
use crate::timing::Load;
use crate::visit::{Input, Owner, Size, Zoom};
use crate::windows::Navigable;
use crate::{Bytes, Field, Piece, Str, Wrong};

/// The number that the host gave a document of this renderer. A renderer names one that it was given, or it breaks the conversation.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Document(pub u32);

impl Field for Document {
    const MOST: usize = u32::MOST;

    fn write(&self, to: &mut Vec<u8>) {
        self.0.write(to);
    }

    fn read(from: &mut Piece<'_>) -> Result<Document, Wrong> {
        u32::read(from).map(Document)
    }
}

choice! {
    /// What the host says to a renderer, which ends where the stream does.
    pub enum ToRenderer {
        /// A document stands in this renderer from here on, and what it finds and its bytes follow. The renderer solves it for `work`
        /// and then rests: a page may have paths without end, so how much of the machine it is worth is the host's to say.
        Commit {
            document: Document,
            paths: Paths,
            /// In the solver's units (renderer/base/src/work.rs).
            work: u32,
            /// How many bytes its paths may take together, and no more than the sandbox allows.
            memory: u64,
        } = 1,
        /// A document of the origin of this one, which is a visit, stands beside it from here on, in the window of this number whose container is
        /// in another renderer: HTML §8.1.2 "agent clusters" has the two reach each other. What it finds and its bytes follow as behind `Commit`,
        /// and its paths, its work and its rest are those of `page`.
        Joins { document: Document, page: Document, window: Navigable, } = 20,
        /// The picker of this number, which `page` said, is shown in a window of this size from now on, and has this number as a document. What the
        /// person does in it comes as the inputs of that, and its pictures are said of it. It ends with `Input::Retires`.
        Picker { document: Document, page: Document, at: u32, picker: u32, size: Size, } = 21,
        /// The next bytes of the `visit::Opens` of a document, before any of its own, and whether they are the last.
        Opens {
            document: Document,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 8,
        /// The next bytes of a document, which came so many milliseconds after its page began, and whether nothing comes behind them. The page
        /// runs in between: each of its paths reads them at that moment.
        Body {
            document: Document,
            at: u32,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
            /// With the last: how long all of them were before their codings.
            length: u64,
        } = 2,
        /// A document that rests goes on for as much work. With none it rests again as soon as it has given back what is beyond `memory`.
        Solve {
            document: Document,
            work: u32,
            /// The same as in `Commit`, from now on. What its paths can do without goes where it is less than they have.
            memory: u64,
            /// How many milliseconds are gone since the page began: the clock of a visit goes no further, and that of another path no further
            /// while a request of it has no answer.
            at: u32,
        } = 3,
        /// The head of the answer to a request, which so many `AnswerHeader`s follow and then its body in `AnswerBytes`.
        Answered {
            request: Request,
            /// The last of its "URL list".
            address: Str<{ ToRenderer::ADDRESS }>,
            /// Whether that has more than one.
            redirected: bool,
            filter: Filter,
            status: u32,
            /// As the server's bytes are, one unit for each.
            status_text: Bytes<{ ToRenderer::HEADER_NAME }>,
            headers: u32,
        } = 4,
        AnswerHeader {
            request: Request,
            name: Str<{ ToRenderer::HEADER_NAME }>,
            value: Bytes<{ ToRenderer::HEADER_VALUE }>,
        } = 5,
        AnswerBytes {
            request: Request,
            bytes: Bytes<{ ToRenderer::BODY }>,
        } = 6,
        /// Nothing more comes for the request. Where it failed or did not leave, an answer that began is none.
        Ended {
            request: Request,
            end: End,
            /// How many milliseconds it took from the first of its messages on.
            took: u32,
        } = 7,
        /// The answer to the `AskFace` of this number: none where the machine has no such font.
        Face {
            ask: u32,
            font: Option<Font>,
        } = 9,
        /// The bytes of a font file that was asked for, which come beside this. One that is there no more has none.
        FontBytes {
            file: File,
            bytes: Option<SharedFont>,
        } = 10,
        /// What a film shows at a time that `films::Does::Shows` named, in that size, and how long: its pixels come beside this, row by row, or it is none.
        FilmPicture {
            document: Document,
            film: Film,
            at: u64,
            size: Size,
            times: Times,
            pixels: Option<SharedFont>,
        } = 49,
        /// The window shows this frame, and this part of the page is to be drawn from now on. Where that is nothing, it shows none of the frames so
        /// far any more.
        Shown {
            document: Document,
            /// 0 before the first.
            frame: u32,
            wants: Wanted,
        } = 11,
        /// The person does this to the document, which is a visit, now: so many milliseconds after the page began. One that rests goes on
        /// with it once it has work again.
        Input {
            document: Document,
            at: u32,
            input: Input,
        } = 12,
        /// The document that this request of a frame asks for is of this renderer, and has this number once all of its answer came. It runs
        /// in the page of the document that asked, with the paths of that, and is no page of its own: it rests and ends with that one.
        /// `referrer`: its `document.referrer`, as far as the redirects behind the request left that. `is_apart`: it is that of a window which a script
        /// opened, and its opener policy keeps it from the documents that the opener is among.
        FrameIs { request: Request, document: Document, referrer: Str<8192>, is_apart: bool, } = 13,
        /// The document that this request led to in another renderer is loaded, so many milliseconds behind the request's end.
        FrameLoaded { request: Request, took: u32, } = 14,
        /// The next bytes of the `visit::Content` of a document, which is a page of the browser's own, and whether they are the last. It has
        /// them by an input that comes with these, so many milliseconds after the page began.
        Content {
            document: Document,
            at: u32,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 15,
        /// This came of the socket that the request opened, so many milliseconds behind the asking. The renderer of all paths is told what
        /// the visit's socket brought, but for `Read`.
        Socket { request: Request, took: u32, hears: Hears, } = 16,
        /// This came of the answer to a request that is wanted as it comes, so many milliseconds behind the asking.
        Stream { request: Request, took: u32, comes: Comes, } = 17,
        /// The next bytes of a `windows::Posted` for the document, and whether they are the last, as `Content` has them.
        Posted {
            document: Document,
            at: u32,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 19,
        /// The next bytes of a `visit::Goes` for the document's page, and whether they are the last, as `Content` has them.
        Goes {
            document: Document,
            at: u32,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 46,
        /// The next bytes of a `visit::Stores` for the document, and whether they are the last, as `Content` has them.
        Stores {
            document: Document,
            at: u32,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 40,
        /// The next bytes of a `records::Compose` for the document, and whether they are the last, as `Content` has them. It causes no send.
        Compose { document: Document, bytes: Bytes<{ ToRenderer::BODY }>, last: bool, } = 44,
        /// The next bytes of a `visited::Seen` for the document, which has all paths, and whether they are the last, as `Content` has them. It is no input
        /// of a path.
        Visited { document: Document, bytes: Bytes<{ ToRenderer::BODY }>, last: bool, } = 48,
        /// Nobody waits any more for the request of the `Compose` of this number. How far it came is said, if it was not made by now.
        ComposeStops { document: Document, number: u32, } = 45,
        /// The next bytes of a `visit::Clip` that the person pastes into the document, and whether they are the last. Nothing else brings a page what
        /// is on the system's clipboard, but for the answer to the document's `Did::ReadsClipboard` of the number in `read`.
        Pasted {
            document: Document,
            at: u32,
            read: Option<u32>,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 23,
        /// What is said of the request beside its answer: before the `Ended` of one, or the head of one that comes in pieces.
        Loaded { request: Request, load: Load, } = 43,
        /// An address that a redirect led the request to did not match the `AskGuard` of this place among its own, from 0 on. The answer comes
        /// behind these: that it failed where the guard is one to enforce. The address itself is not told.
        Violates { request: Request, guard: u32, } = 18,
        /// The next bytes of the `service_workers::Registration` whose active worker serves the document that this request brings, and whether they are
        /// the last. They come before its answer.
        Served { request: Request, bytes: Bytes<{ ToRenderer::BODY }>, last: bool, } = 47,
        /// A file that the person chose for a control of this document, of this name and type, changed last so many milliseconds after 1970 began. Its
        /// bytes follow, and behind the last file `Input::Chosen`.
        File { document: Document, name: Str<1024>, kind: Str<256>, modified: u64, } = 41,
        FileBytes { document: Document, bytes: Bytes<{ ToRenderer::BODY }>, } = 42,
    }
}

impl ToRenderer {
    pub const ADDRESS: usize = 32 * 1024;
    pub const BODY: usize = 48 * 1024;
    pub const HEADER_NAME: usize = 1024;
    pub const HEADER_VALUE: usize = 48 * 1024;
}

choice! {
    /// What a renderer says to the host.
    pub enum ToHost {
        /// The document came to what is not built: what else is said of it may lack what lies behind. Said once of each, and again
        /// where the visit comes to it behind another path.
        Gap {
            document: Document,
            what: Str<256>,
            /// Which of several things of the page it is about, or nothing: such are one gap of several.
            of: Str<256>,
            on: On,
        } = 1,
        /// On a path of the document a script threw this and nothing caught it, so what lies behind was not run there. Said once
        /// of each, as a gap is, of which the text is cut to what fits.
        Threw {
            document: Document,
            what: Str<256>,
            on: On,
        } = 2,
        /// The document did its work, or has none left. What waits is what `Solve` would go on with.
        Resting {
            document: Document,
            waits: Waits,
            /// How far the visit is, in milliseconds since the page began, by its own clock: what it did before was said.
            at: u32,
            /// How many `Input`s of the document it had by then, and whether the frame that shows what the last of them came to is still to come.
            inputs: u32,
            is_awaited: bool,
            /// How many bytes the renderer has, all documents together.
            memory: u64,
            /// How much work the document did since it was committed, of which `Solve` gives it so much at once.
            done: u64,
            /// How much of that went into making paths again whose worlds had gone.
            again: u64,
            visit: VisitIs,
            /// How much of it went into paths that had come to their end and heard then what the visit heard of other renderers, and how often one did.
            heard: u64,
            woken: u64,
        } = 3,
        /// The renderer ends at a check of its own, which it states with its place.
        Crashed {
            what: Str<4096>,
        } = 4,
        /// A path of the document asks for something, and every path that asks the same has the answer. So many `AskHeader`s and so
        /// many bytes in `AskBytes` follow, and nothing else before them.
        ///
        /// What the zone makes of each part stands at it. Checked: a renderer that says what no page comes to is ended (`solving::shapes` of the
        /// host). Derived: the zone has it from its own record. Trusted: a page of that origin may choose it freely, so a lie wins nothing.
        Ask {
            /// Checked: one of this renderer's. Who asks, its address and its origin are derived from it.
            document: Document,
            /// Trusted: the others have less than `Itself`.
            client: Client,
            /// Checked: the number behind the last.
            request: Request,
            /// Trusted: it only has the page's solver wait less for the visit. Checked of a visit, which has neither.
            way: Way,
            /// When the path asked, in milliseconds since the page began, by the page's own clock, which may be ahead of the
            /// zone's. Trusted: the request leaves no sooner.
            at: u32,
            /// Checked, by the destination and the mode. Whether a preflight goes before it is derived from it, the headers and the mode.
            method: Str<256>,
            /// Checked: its scheme.
            address: Str<{ ToRenderer::ADDRESS }>,
            /// Checked, by the destination. What of the answer the renderer has goes by it and by where the answer came from.
            mode: Mode,
            /// Trusted: which cookies there are for the origin is derived, and Fetch §4.10 CORS check asks the server for more with "include".
            credentials: Credentials,
            /// Checked: "only-if-cached" is for the page's own origin. Else trusted.
            cache: Cache,
            /// Trusted: what comes of a redirect is the zone's to say, whichever it is.
            redirect: Redirect,
            /// Checked: it goes with this method, these headers and this mode. `Sec-Fetch-Dest` says it.
            destination: Destination,
            /// The renderer's earlier request that brought the style sheet or the module script which names this one. Checked: such a one came, and
            /// a sheet or a script can name what has this destination. Its address, which `Referer` says, is derived.
            by: Option<Request>,
            /// What the page states for this request. Trusted.
            policy: Policy,
            /// Fetch §2.2.5 "referrer", where a script named another than its document. Checked: it is of the document's origin, or one that the zone told
            /// this service worker of a request.
            referrer: Option<Str<8192>>,
            /// Fetch §2.2.5 "initiator" is "prefetch". Checked: it is a GET with nothing else.
            is_prefetch: bool,
            /// Fetch §2.2.5 "keepalive": it goes on when the document that asks is left. Derived where its body is
            /// longer than Fetch §4.6 has for all such: it ends then. Else trusted.
            keepalive: bool,
            /// Local Network Access §3.1.2 `targetAddressSpace`. Checked: a script asks for it itself. The request then goes to a server of that space alone, by plain HTTP too.
            target: Option<AddressSpace>,
            /// Of a request for a frame's document alone. Its number then names what the frame shows, where that is in another renderer. Checked: it
            /// is there where the destination and the mode are a frame's. What it says of the document that comes only takes from what that may.
            frame: Option<FrameOf>,
            /// Trusted: with one, less comes.
            integrity: Str<{ 8 * 1024 }>,
            /// So many `AskGuard`s follow before the headers. Trusted: they only narrow.
            guards: u32,
            /// Checked, as the method.
            headers: u32,
            /// None for a request without a body. Checked: none goes with GET and HEAD.
            bytes: Option<u32>,
            /// Checked, by the destination: who has the answer as it comes.
            wants: Wants,
        } = 5,
        /// Content Security Policy Level 3 §4.1.2: what a policy of who asks still has to say of the addresses that redirects lead to. The
        /// zone follows none that a guard which is enforced does not match, and tells of one that does not by its place among these. It can
        /// only narrow what the zone lets through. Of the document of a frame whose address no server is asked for, a whole policy of who
        /// navigates, which that document has too: HTML §7.1.7 "determine navigation params policy container".
        AskGuard {
            request: Request,
            is_enforced: bool,
            /// The "self-origin" of the policy, serialized.
            own: Str<{ ToRenderer::HEADER_NAME }>,
            /// The value of its directive, or the policy.
            words: Str<{ ToRenderer::BODY }>,
        } = 16,
        AskHeader {
            request: Request,
            name: Str<{ ToRenderer::HEADER_NAME }>,
            value: Bytes<{ ToRenderer::HEADER_VALUE }>,
        } = 6,
        AskBytes {
            request: Request,
            bytes: Bytes<{ ToRenderer::BODY }>,
        } = 7,
        /// The renderer asks the machine's fonts something, by a number that is greater than those before it. The answer holds for all
        /// its paths, whenever they ask the same.
        AskFace {
            ask: u32,
            question: Question,
        } = 9,
        /// It asks for the bytes of a file that a `Face` named, once of each.
        AskFont {
            file: File,
        } = 10,
        /// The next bytes of a `records::Long` about the document, and whether they are its last. Nothing else comes between them.
        Part {
            document: Document,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 8,
        /// The document has this picture now. It stands between any two others, those of a request or a `records::Long` too, since it is
        /// drawn while they are said.
        Drawn {
            document: Document,
            frame: Frame,
        } = 11,
        /// No frame of the visit shows any more what this request led to in another renderer.
        FrameGone { document: Document, request: Request, } = 12,
        /// The frame of the visit that shows what this request led to in another renderer has a content box of this size and this owner from now
        /// on. The first comes behind the word that it is there, and before that the document does not begin.
        FrameSized { document: Document, request: Request, size: Size, zoom: Zoom, owner: Owner, } = 17,
        /// The visit does this with the socket that the request opens.
        Socket { request: Request, says: Says, } = 13,
        /// Fetch §4 "terminate" of a fetch controller: the visit wants no answer to the request any more. What the zone says of it until it
        /// has said its end crossed this.
        Cancel { request: Request, } = 14,
        /// The visit has taken so many more bytes of what came of the request by `ToRenderer::Stream`.
        Taken { request: Request, bytes: u32, } = 15,
        /// Something that the person sees of the visit is another at this moment, in milliseconds since the page began, by itself. One that
        /// rests until later goes on then. Where that is late its clock does not stand for it.
        Moves { document: Document, at: u32, } = 18,
        /// To an `Input::Draws` of this number: the frame of this number, or one behind it, shows the document as it was when that came to it.
        IsDrawn { document: Document, number: u32, frame: u32, } = 19,
        /// The visit does this with a film of its own.
        Film { document: Document, film: Film, does: films::Does, } = 20,
    }
}

choice! {
    /// Which paths of a document a renderer runs. The person's page is in one renderer and the solver's work on it in another, so that
    /// neither holds the other up, or ends with it.
    pub enum Paths {
        /// The visit alone: it says what the page did and what it shows, and nothing of what a solver learns.
        Visit = 1,
        /// All of them, that of the visit too, whose requests have the answers that the visit was given.
        All = 2,
    }
}

choice! {
    /// Where a page came to something. What a visit comes to is a defect of the browser or the page's own; on another path it may be
    /// that no visit goes there.
    pub enum On {
        /// The path that is the visit.
        Visit = 1,
        /// The same, behind another path of which it was said.
        VisitToo = 2,
        /// A path that other answers or other texts lead to.
        Other = 3,
        /// No path: it is so of the page.
        Page = 4,
    }
}

choice! {
    /// How far the path of the visit is, in the renderer that has all paths: until it stands nobody does anything to the page there, and the results lack what
    /// comes of that.
    pub enum VisitIs {
        /// It has work.
        Goes = 1,
        /// For the answer to this request.
        Waits { request: Request, } = 2,
        /// The loaded page stood, for somebody to do something, behind so much work of the document.
        Stood { done: u64, } = 3,
    }
}

choice! {
    /// What of a document waits, the first of these that there is.
    pub enum Waits {
        /// Paths that no run has taken yet.
        Paths = 1,
        /// Searches for texts that lead where a path has been already, the next of them given so many texts so far.
        Searches { tried: u32, } = 2,
        Nothing = 3,
        /// The answers to requests that were asked, and no other path.
        Answers = 4,
        /// Paths that do one more thing to the page from outside, the next of them behind so many.
        Acts { behind: u32, } = 5,
        /// The moment at which the visit does something by itself, or a path that a request without an answer holds, in milliseconds since the
        /// page began.
        Time { at: u32, } = 6,
        /// More memory than there is for its paths: none goes on.
        Memory = 7,
    }
}
