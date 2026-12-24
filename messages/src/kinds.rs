//! The messages, by who reads them. Every one names the document it is about, or a request that was made for one; none states an
//! origin, which the host takes from its own record of the document.

use crate::field::{choice, record};
use crate::fonts::{File, Font, Question};
use crate::requests::{Cache, Credentials, Destination, End, Filter, Mode, Redirect, Request, Way};
use crate::{Bytes, Field, List, Piece, Str, Wrong};

/// The number that the host gave a document of this renderer. A renderer names one that it was given, or it breaks the conversation.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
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
            /// In the solver's units (renderer/base/src/work.rs), each turn of the solver counted whole.
            work: u32,
        } = 1,
        /// The next bytes of the `visit::Opens` of a document, before any of its own, and whether they are the last.
        Opens {
            document: Document,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 8,
        /// The next bytes of a document, and whether they are its last.
        Body {
            document: Document,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 2,
        /// A document that rests goes on for as much work.
        Solve {
            document: Document,
            work: u32,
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
        /// The next bytes of a font file that was asked for, and whether they are its last. One that is there no more has none.
        FontBytes {
            file: File,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 10,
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
        /// An attack that ran its program on this document, where every step was the page's own.
        Found {
            document: Document,
            finding: Finding,
        } = 1,
        /// The document came to what is not built: what else is said of it may lack what lies behind. Said once of each.
        Gap {
            document: Document,
            what: Str<256>,
        } = 2,
        /// On a path of the document a script threw this and nothing caught it, so what lies behind was not run there. Said once
        /// of each, of which the text is cut to what fits.
        Threw {
            document: Document,
            what: Str<256>,
        } = 3,
        /// The document did its work, or has none left. What waits is what `Solve` would go on with.
        Resting {
            document: Document,
            waits: Waits,
        } = 4,
        /// The renderer ends at a check of its own, which it states with its place.
        Crashed {
            what: Str<4096>,
        } = 5,
        /// A path of the document asks for something, and every path that asks the same has the answer. So many `AskHeader`s and so
        /// many bytes in `AskBytes` follow, and nothing else before them.
        Ask {
            document: Document,
            request: Request,
            way: Way,
            /// When the path asked, in milliseconds since the page began, by the page's own clock, which may be ahead of the
            /// zone's: the request leaves no sooner.
            at: u32,
            method: Str<256>,
            address: Str<{ ToRenderer::ADDRESS }>,
            mode: Mode,
            credentials: Credentials,
            cache: Cache,
            redirect: Redirect,
            destination: Destination,
            /// Fetch §2.2.5 "initiator" is "prefetch".
            is_prefetch: bool,
            integrity: Str<{ 8 * 1024 }>,
            headers: u32,
            /// None for a request without a body.
            bytes: Option<u32>,
        } = 6,
        AskHeader {
            request: Request,
            name: Str<{ ToRenderer::HEADER_NAME }>,
            value: Bytes<{ ToRenderer::HEADER_VALUE }>,
        } = 7,
        AskBytes {
            request: Request,
            bytes: Bytes<{ ToRenderer::BODY }>,
        } = 8,
        /// The renderer asks the machine's fonts something, by a number that is greater than those before it. The answer holds for all
        /// its paths, whenever they ask the same.
        AskFace {
            ask: u32,
            question: Question,
        } = 10,
        /// It asks for the bytes of a file that a `Face` named, once of each.
        AskFont {
            file: File,
        } = 11,
        /// The next bytes of a `records::Long` about the document, and whether they are its last. Nothing else comes between them.
        Part {
            document: Document,
            bytes: Bytes<{ ToRenderer::BODY }>,
            last: bool,
        } = 9,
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
    }
}

record! {
    pub struct Finding {
        pub sink: Sink,
        /// What the attacker sets, in the order the page reads it.
        pub steps: List<Step, 3>,
        /// Whether one of them is an address that the server was not asked for, which may answer another document there.
        pub not_asked: bool,
    }
}

record! {
    pub struct Step {
        pub source: Source,
        pub text: Str<{ 16 * 1024 }>,
    }
}

choice! {
    /// What an attacker's page sets of a page that it opens.
    pub enum Source {
        /// The name of the window.
        Name = 1,
        /// The fragment of the address, with its `#`.
        Fragment = 2,
        /// The query of the address, with its `?`.
        Query = 3,
    }
}

choice! {
    /// Where a text became a program.
    pub enum Sink {
        /// HTML §8.4.3 document.write()
        DocumentWrite = 1,
        /// HTML §8.5.5 The innerHTML property
        InnerHtml = 2,
        /// HTML §8.5.6 The outerHTML property
        OuterHtml = 3,
        /// HTML §8.5.7 The insertAdjacentHTML() method
        InsertAdjacentHtml = 4,
    }
}
