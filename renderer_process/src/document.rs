//! A document that the zone sent, and what the solver says of it in the zone's terms.

use crate::images::{self, Asked, Files};
use crate::records::{Texts, renewed, set};
use crate::visit::{Found, Told, all_of, done, filled, goes_on, posted, proposed, seen, stored};
use apiclient_messages::records::Compose;
use apiclient_messages::visit::{self, Content, Goes, Input as Given, Opens, Size, Stores};
use apiclient_messages::visited::Seen;
use apiclient_messages::windows::{Posted, Proposed};
use apiclient_messages::{Document as Number, On, Paths, Str, ToHost, Waits, custom_data};
use encoding::{Decoder, Encoding};
use renderer_faces::Shared;
use renderer_html::encoding as sniffed;
use renderer_js::store::Store;
use renderer_solver::record::{Better, Question, Record};
use renderer_solver::{
    Ask, Attacked, Came, Clip, Comes, ComposeInput, Composed, End, Ends, Explorer, Finding, Finds,
    Input, Load, Present, Proposal, Renewed, Shown, Sizes, TextPiece, Visit, Window, picker,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A document on its way.
enum Coming {
    /// What it finds comes, as so many bytes of an `Opens` so far.
    Opens(Vec<u8>),
    /// So many of its bytes came, and not enough yet to know their encoding, or a picture whole.
    Bytes { opens: Box<Opens>, body: Vec<u8> },
    /// What makes the text of the bytes that are still to come, behind so many.
    Text(Box<Decoder>, u64),
    /// All is there.
    Whole,
}

/// What comes of its next bytes.
enum Next {
    /// It begins, with the first of its text, or its file where that is a picture.
    Begins(Box<Begun>, String),
    /// `Sizes`: once that is the last.
    Text(String, Option<Sizes>),
}

/// What a document finds.
struct Begun {
    opens: Box<Opens>,
    file: Vec<u8>,
    encoding: Encoding,
    /// How large it was, where all of it is there.
    sizes: Option<Sizes>,
}

impl Finds for Begun {
    fn visit(&self, run: &mut dyn FnMut(&Visit<'_>)) {
        let found = Found::new(&self.opens, &self.file);
        run(&found.visit(true, self.encoding, self.sizes.unwrap_or_default()));
    }
}

impl Coming {
    fn opens(&mut self, bytes: &[u8], last: bool) {
        let Coming::Opens(all) = self else {
            panic!("what a document finds came behind its last part");
        };
        all.extend_from_slice(bytes);
        if last {
            let opens = Opens::of(all).expect("the zone says what a document finds");
            *self = Coming::Bytes {
                opens: Box::new(opens),
                body: Vec::new(),
            };
        }
    }

    /// None where too few came by now. `last`: how long the last of them have all been before their codings.
    fn body(&mut self, bytes: &[u8], last: Option<u64>) -> Option<Next> {
        let sizes = |decoded: u64| last.map(|encoded| Sizes { encoded, decoded });
        let (opens, body) = match self {
            Coming::Text(decoder, count) => {
                *count += bytes.len() as u64;
                let (text, sizes) = (decoded(decoder, bytes, last.is_some()), sizes(*count));
                if last.is_some() {
                    *self = Coming::Whole;
                }
                return Some(Next::Text(text, sizes));
            }
            Coming::Bytes { opens, body } => (opens, body),
            _ => panic!("bytes of a document came before what it finds, or behind its last"),
        };
        body.extend_from_slice(bytes);
        let (count, whole) = (body.len() as u64, last.is_some());
        let of = mime_sniff::Comes::of(&opens.kind).expect("the zone gives what is shown");
        let is_picture = of == mime_sniff::Comes::Picture;
        let header = Encoding::of_label(&opens.charset);
        if !whole && (is_picture || !sniffed::is_settled(body, of.into(), header)) {
            return None;
        }
        let (encoding, mark) = match is_picture {
            true => (Encoding::UTF_8, 0),
            false => sniffed::of(body, of.into(), header, None),
        };
        let mut decoder = Decoder::new(encoding);
        let (text, file) = match is_picture {
            true => (String::new(), std::mem::take(body)),
            false => (decoded(&mut decoder, &body[mark..], whole), Vec::new()),
        };
        let rest = match whole {
            true => Coming::Whole,
            false => Coming::Text(Box::new(decoder), count),
        };
        let Coming::Bytes { opens, .. } = std::mem::replace(self, rest) else {
            unreachable!("it was just looked at");
        };
        let begun = Begun {
            opens,
            file,
            encoding,
            sizes: sizes(count),
        };
        Some(Next::Begins(Box::new(begun), text))
    }
}

/// A document that stands beside the first: its window, and what the solver of the page calls it.
struct Beside {
    window: u32,
    number: u32,
    coming: Coming,
}

pub struct Document<'s> {
    /// Which of its paths run here.
    paths: Paths,
    /// How many bytes its paths may take.
    memory: usize,
    /// It rests once this is done.
    pub work: u32,
    coming: Coming,
    /// None before enough of it came.
    explorer: Option<Box<Explorer<'s>>>,
    /// What the person did before that, each with its moment.
    done_early: Vec<(f64, renderer_solver::Input)>,
    /// The same of what other solvers said.
    said_early: Vec<Proposal>,
    /// What the visit of a page that is solved asked for and kept before that.
    seen_early: Vec<renderer_solver::Seen>,
    beside: HashMap<Number, Beside>,
    gaps: Known,
    /// The texts that its records name.
    pub texts: Texts,
    threw: Known,
    /// So many bytes of the next `Content` or `Posted` came: none of one stands between those of another.
    content: Vec<u8>,
    /// And of a text that the person pastes.
    pasted: Vec<u8>,
    /// The files that the person chose, until they are the page's: `Input::Chosen` of the messages.
    files: Vec<renderer_solver::File>,
    /// How many inputs it was given.
    pub inputs: u32,
    /// Whether its next turn is due: it has its bytes, work left, and more to do than to wait for the zone.
    pub runs: bool,
    /// The moment that it said last at which something of it moves.
    moves: Option<u32>,
    /// How much work it did.
    pub done: u64,
    /// How much of that its paths did, by which a recording knows when something was heard.
    pub of_paths: u64,
    /// The moment that the zone said last, and when it did.
    told: Option<(u32, Instant)>,
}

/// What is said of a document, before its number.
pub enum Said {
    /// With what of the page it is about, where that has several such.
    Gap(Str<256>, Str<256>, On),
    Threw(Str<256>, On),
}

/// What was said already, and whether of the visit.
#[derive(Default)]
struct Known(HashMap<(Str<256>, Str<256>), bool>);

impl Known {
    /// What is to be said of it now, if anything.
    fn of(&mut self, what: &str, is_visits: bool) -> Option<(Str<256>, On)> {
        let (what, _, on) = self.one_of(what, "", is_visits)?;
        Some((what, on))
    }

    /// The same of one thing of several.
    fn one_of(
        &mut self,
        what: &str,
        of: &str,
        is_visits: bool,
    ) -> Option<(Str<256>, Str<256>, On)> {
        let what = (Str::cut(what), Str::cut(of));
        let on = match self.0.insert(what.clone(), is_visits) {
            None if is_visits => On::Visit,
            None => On::Other,
            Some(false) if is_visits => On::VisitToo,
            Some(was) => {
                self.0.insert(what, was);
                return None;
            }
        };
        Some((what.0, what.1, on))
    }
}

impl Said {
    pub fn of(self, document: Number) -> ToHost {
        match self {
            Said::Gap(what, of, on) => ToHost::Gap {
                document,
                what,
                of,
                on,
            },
            Said::Threw(what, on) => ToHost::Threw { document, what, on },
        }
    }
}

/// The text of the next bytes, which has whole characters alone: what a piece has of one that goes on in the next is kept.
fn decoded(decoder: &mut Decoder, bytes: &[u8], last: bool) -> String {
    let mut units = Vec::with_capacity(bytes.len());
    decoder.decode(bytes, last, &mut units);
    String::from_utf16(&units).expect("a decoder makes whole characters")
}

impl<'s> Document<'s> {
    pub fn new(paths: Paths, work: u32, memory: usize) -> Document<'s> {
        Document {
            paths,
            memory,
            work,
            coming: Coming::Opens(Vec::new()),
            explorer: None,
            done_early: Vec::new(),
            said_early: Vec::new(),
            beside: HashMap::new(),
            gaps: Known::default(),
            texts: Texts::default(),
            threw: Known::default(),
            seen_early: Vec::new(),
            content: Vec::new(),
            pasted: Vec::new(),
            files: Vec::new(),
            inputs: 0,
            runs: false,
            moves: None,
            done: 0,
            of_paths: 0,
            told: None,
        }
    }

    /// Another document of its origin stands beside it: see `ToRenderer::Joins`.
    pub fn joins(&mut self, document: Number, window: u32, number: u32) {
        let beside = Beside {
            window,
            number,
            coming: Coming::Opens(Vec::new()),
        };
        let was = self.beside.insert(document, beside);
        assert!(was.is_none(), "{document:?} stands here already");
    }

    /// The picker that it said by the number `picker` is shown as a document beside it: see `ToRenderer::Picker`.
    pub fn picks(&mut self, document: Number, (picker, number): (u32, u32), at: u32, size: &Size) {
        let window = picker::WINDOWS | document.0;
        let beside = Beside {
            window,
            number,
            coming: Coming::Whole,
        };
        let was = self.beside.insert(document, beside);
        assert!(was.is_none(), "{document:?} stands here already");
        let shown = Input::Picker {
            number: picker,
            window,
            document: number,
            size: [size.width, size.height],
        };
        self.does(at, shown);
    }

    /// Takes the next bytes of what it finds, or what one beside it does.
    pub fn opens(&mut self, document: Number, bytes: &[u8], last: bool) {
        let beside = self.beside.get_mut(&document);
        let coming = beside.map_or(&mut self.coming, |beside| &mut beside.coming);
        coming.opens(bytes, last);
    }

    /// Takes the next bytes, which came at that moment, and begins once enough are there to say what they are.
    pub fn body(
        &mut self,
        store: &'s Store,
        (faces, files): (&Shared, &Arc<Files>),
        (bytes, at): (&[u8], u32),
        last: Option<u64>,
    ) {
        let Some(next) = self.coming.body(bytes, last) else {
            return;
        };
        let (begun, markup) = match next {
            Next::Begins(begun, markup) => (begun, markup),
            Next::Text(text, sizes) => {
                let explorer = self.solver();
                if !text.is_empty() {
                    explorer.reads(TextPiece::Text(&text), at.into());
                }
                if let Some(sizes) = sizes {
                    explorer.reads(TextPiece::End(sizes), at.into());
                }
                self.runs = self.work > 0;
                return;
            }
        };
        let is_visit = self.paths == Paths::Visit;
        let found = Found::new(&begun.opens, &begun.file);
        let visit = found.visit(is_visit, begun.encoding, begun.sizes.unwrap_or_default());
        let mut explorer = match last.is_some() {
            true => Explorer::within(self.memory, store, &markup, &visit),
            false => {
                let mut explorer = Explorer::in_pieces(self.memory, store, &visit);
                explorer.reads(TextPiece::Text(&markup), at.into());
                explorer
            }
        };
        explorer.measures_with(Box::new(faces.clone()));
        let files = files.clone();
        explorer.reads_images_with(Box::new(Asked(files)));
        if is_visit {
            explorer.paints_with(faces.clone());
        }
        for (at, input) in self.done_early.drain(..) {
            match is_visit {
                true => explorer.does(at, input),
                false => explorer.is_told(at, input),
            }
        }
        for said in self.said_early.drain(..) {
            explorer.is_proposed(said);
        }
        for seen in self.seen_early.drain(..) {
            explorer.sees(&seen);
        }
        self.explorer = Some(Box::new(explorer));
        self.runs = true;
    }

    /// The same of a document beside it, which begins at a moment of the page.
    pub fn body_beside(&mut self, document: Number, (bytes, at): (&[u8], u32), last: Option<u64>) {
        let beside = self.beside.get_mut(&document);
        let Beside {
            window,
            number,
            coming,
        } = beside.expect("it was said to stand here");
        let (window, number) = (*window, *number);
        let Some(next) = coming.body(bytes, last) else {
            return;
        };
        let (text, sizes) = match next {
            Next::Begins(finds, text) => {
                let sizes = finds.sizes;
                let kind = mime_sniff::Comes::of(&finds.opens.kind);
                let is_picture = kind == Some(mime_sniff::Comes::Picture);
                let joins = Input::Joins {
                    window,
                    number,
                    finds,
                };
                self.tells(at, joins);
                // Its file is in what it finds.
                if is_picture {
                    return;
                }
                (text, sizes)
            }
            Next::Text(text, sizes) => (text, sizes),
        };
        let text = Some(text).filter(|text| !text.is_empty());
        for text in text
            .map(TextPiece::Text)
            .into_iter()
            .chain(sizes.map(TextPiece::End))
        {
            self.tells(at, Input::Reads { number, text });
        }
    }

    fn solver(&mut self) -> &mut Explorer<'s> {
        let explorer = self.explorer.as_mut();
        explorer.expect("a document runs once enough of it came")
    }

    /// How much of what it did went into making paths again.
    pub fn again(&self) -> u64 {
        self.explorer.as_ref().map_or(0, |of| of.counts.again)
    }

    /// See `ToHost::Resting`: how much of what it did was of paths that heard another renderer at their end, and how many times one did.
    pub fn at_end(&self) -> [u64; 2] {
        self.explorer.as_ref().map_or([0; 2], |of| of.counts.heard)
    }

    pub fn is_visits(&self) -> bool {
        self.paths == Paths::Visit
    }

    pub fn is_painted(&self) -> bool {
        self.explorer.as_ref().is_some_and(|of| of.is_painted())
    }

    /// The next picture of the visit, with the number of the document beside this one that it is of, or 0, and when the page was so. What was
    /// left out of it is said.
    pub fn picture(&mut self, say: &mut dyn FnMut(Said)) -> Option<(u32, u32, Shown)> {
        let explorer = self.explorer.as_mut()?;
        let (number, at, shown) = explorer.picture()?;
        if let Shown::Page(picture) = &shown {
            for what in &picture.painted.gaps {
                if let Some((what, on)) = self.gaps.of(what, true) {
                    say(Said::Gap(what, Str::cut(""), on));
                }
            }
        }
        Some((number, at as u32, shown))
    }

    /// The documents that are painted as `Input::Draws` wants them, by the number of each, with that of the asking and the moment of it.
    pub fn is_drawn(&mut self) -> Vec<(u32, u32, u32)> {
        let all = self.explorer.as_mut().map(|of| of.is_drawn());
        let all = all.unwrap_or_default().into_iter();
        all.map(|(of, number, at)| (of, number, at.ceil() as u32))
            .collect()
    }

    /// The document at rest goes on for as much work, so many milliseconds after the page began.
    ///
    /// Its paths may take `memory` bytes from now on. A person's visit has one path, which is not to be made again.
    pub fn solve(&mut self, work: u32, memory: usize, at: u32) {
        if self.paths == Paths::All {
            self.solver().limit(memory);
        }
        self.solver().clock(at.into());
        self.told = Some((at, Instant::now()));
        self.work = work;
        self.runs = true;
    }

    /// Takes the next bytes of what this page of the browser's own holds from now on.
    pub fn content(&mut self, at: u32, bytes: &[u8], last: bool) {
        self.content.extend_from_slice(bytes);
        if last {
            let bytes = std::mem::take(&mut self.content);
            let content = Content::of(&bytes).expect("the zone says what its page holds");
            self.does(at, filled(&content));
        }
    }

    /// A file that the person chose, and the next bytes of the last one.
    pub fn file(&mut self, name: &str, kind: &str, modified: u64) {
        self.files.push(renderer_solver::File {
            name: name.to_owned(),
            kind: kind.to_owned(),
            modified: modified as f64,
            bytes: Vec::new(),
        });
    }

    pub fn file_bytes(&mut self, bytes: &[u8]) {
        let file = self.files.last_mut().expect("the zone names it before");
        file.bytes.extend_from_slice(bytes);
    }

    /// The next bytes of a message from a document of another renderer.
    pub fn posted(&mut self, at: u32, bytes: &[u8], last: bool) {
        self.content.extend_from_slice(bytes);
        if last {
            let bytes = std::mem::take(&mut self.content);
            let message = Posted::of(&bytes).expect("the zone says what it brings");
            self.does(at, posted(message));
        }
    }

    /// The next bytes of what a path of another document's solver said.
    pub fn proposed(&mut self, bytes: &[u8], last: bool) {
        self.content.extend_from_slice(bytes);
        if last {
            let bytes = std::mem::take(&mut self.content);
            let said = Proposed::of(&bytes).expect("the zone says what it brings");
            let said = proposed(&said);
            self.inputs += 1;
            match &mut self.explorer {
                Some(explorer) => explorer.is_proposed(said),
                None => self.said_early.push(said),
            }
            self.runs = self.work > 0;
        }
    }

    /// See [`renderer_solver::Explorer::proposes`].
    pub fn proposes(&mut self) -> Vec<Proposal> {
        self.solver().proposes()
    }

    /// The next bytes of what it does for a traversal of its page's history.
    pub fn goes(&mut self, at: u32, bytes: &[u8], last: bool) {
        self.content.extend_from_slice(bytes);
        if last {
            let bytes = std::mem::take(&mut self.content);
            let goes = Goes::of(&bytes).expect("the zone says where it goes");
            self.does(at, goes_on(goes));
        }
    }

    /// The next bytes of what the stores of a document have by another, this one or one beside it.
    pub fn stores(&mut self, (document, at): (Number, u32), bytes: &[u8], last: bool) {
        self.content.extend_from_slice(bytes);
        if last {
            let bytes = std::mem::take(&mut self.content);
            let stores = Stores::of(&bytes).expect("the zone says what they have");
            let window = self.beside.get(&document).map_or(0, |of| of.window);
            let input = stored(window, stores, &mut self.files);
            self.does(at, input);
        }
    }

    /// The next bytes of what the person pastes, or of what a document reads from the clipboard under a number.
    pub fn pasted(
        &mut self,
        (document, at): (Number, u32),
        read: Option<u32>,
        bytes: &[u8],
        last: bool,
    ) {
        self.pasted.extend_from_slice(bytes);
        if last {
            let bytes = std::mem::take(&mut self.pasted);
            let clip = visit::Clip::of(&bytes).expect("the zone says what it brings");
            let clip = Clip {
                text: clip.text.map(|text| text.to_string()),
                html: clip.html.map(|html| html.to_string()),
                part: clip.part,
                picture: clip.picture.and_then(|file| images::png_of(&file)),
                custom: clip
                    .custom
                    .and_then(|of| custom_data::read(&of))
                    .unwrap_or_default(),
            };
            let window = self.beside.get(&document).map_or(0, |of| of.window);
            self.does(
                at,
                match read {
                    None => Input::Pastes(clip),
                    Some(number) => Input::HasClipboard {
                        window,
                        number,
                        clip: Some(clip),
                    },
                },
            );
        }
    }

    /// The next bytes of what the page's visit asked for or kept.
    pub fn sees(&mut self, bytes: &[u8], last: bool) {
        self.content.extend_from_slice(bytes);
        if last {
            let bytes = std::mem::take(&mut self.content);
            let of = Seen::of(&bytes).expect("the zone says what the visit did");
            let seen = seen(&of);
            match &mut self.explorer {
                Some(explorer) => explorer.sees(&seen),
                None => self.seen_early.push(seen),
            }
        }
    }

    /// The next bytes of a request that is to be made again.
    pub fn composes(&mut self, bytes: &[u8], last: bool) {
        self.content.extend_from_slice(bytes);
        if last {
            let bytes = std::mem::take(&mut self.content);
            let of = Compose::of(&bytes).expect("the zone says what is set");
            let inputs: Vec<ComposeInput> = of.inputs.iter().map(set).collect();
            let replies: Vec<Renewed> = of.replies.iter().map(renewed).collect();
            let cookies: Vec<&str> = of.cookies.iter().map(|of| &**of).collect();
            let present = Present {
                time: of.time as f64,
                seed: of.seed,
                cookies: &cookies,
            };
            self.solver()
                .compose(of.number, of.record, (&inputs, &replies), &present);
            self.runs = self.work > 0;
        }
    }

    pub fn stops_composing(&mut self, number: u32) {
        self.solver().stops_composing(number);
        self.runs = self.work > 0;
    }

    /// What came of these since this was asked last.
    pub fn composed(&mut self) -> Vec<(u32, Composed)> {
        std::mem::take(&mut self.solver().composed)
    }

    /// The person does this now to the document, this one or one beside it. It goes on with it once it has work.
    pub fn person(&mut self, document: Number, at: u32, input: &Given) {
        let window = self.beside.get(&document).map_or(0, |of| of.window);
        if *input == Given::Retires {
            self.beside.remove(&document);
        }
        let input = match input {
            Given::Chosen { number, is_left } => {
                let files = std::mem::take(&mut self.files);
                renderer_solver::Input::Chosen(*number, (!is_left).then_some(files))
            }
            Given::Draws { number } => Input::Draws {
                document: self.beside.get(&document).map_or(0, |of| of.number),
                number: *number,
            },
            input => done(window, input),
        };
        self.does(at, input);
    }

    /// The `about:blank` in the window that one of the documents opened is one beside them from now on: see `Input::Stands` of the messages.
    pub fn stands(
        &mut self,
        (document, number): (Number, u32),
        at: u32,
        (window, sizes): (u32, Window),
    ) {
        let coming = Coming::Whole;
        let beside = Beside {
            window,
            number,
            coming,
        };
        let was = self.beside.insert(document, beside);
        assert!(was.is_none(), "{document:?} stands here already");
        let input = Input::Stands {
            window,
            number,
            sizes,
        };
        self.does(at, input);
    }

    fn does(&mut self, at: u32, input: Input) {
        self.inputs += 1;
        self.tells(at, input);
    }

    fn tells(&mut self, at: u32, input: Input) {
        let Some(explorer) = &mut self.explorer else {
            return self.done_early.push((at.into(), input));
        };
        match self.paths {
            Paths::Visit => explorer.does(at.into(), input),
            Paths::All => explorer.is_told(at.into(), input),
        }
        self.runs = self.work > 0;
    }

    /// How many milliseconds old the page is on the visit, by its own clock.
    pub fn visit_at(&mut self) -> u32 {
        self.solver().visit_at() as u32
    }

    /// Whether the frame that shows what the person did last is still to come.
    pub fn is_awaited(&mut self) -> bool {
        self.solver().is_awaited()
    }

    /// The requests that its paths made since this was asked last.
    pub fn asks(&mut self) -> Vec<Ask> {
        self.solver().asks()
    }

    /// What the solver says of the requests that the paths made, since this was asked last: the questions that led there, records, and what may
    /// stand better in the holes of records.
    pub fn records(&mut self) -> (Vec<Question>, Vec<Record>, Vec<Better>) {
        let solver = self.solver();
        let questions = std::mem::take(&mut solver.questions);
        let records = std::mem::take(&mut solver.records);
        let better = std::mem::take(&mut solver.better);
        match self.paths {
            Paths::Visit => (Vec::new(), Vec::new(), Vec::new()),
            Paths::All => (questions, records, better),
        }
    }

    /// What the page did on the visit since this was asked last, in its order, none for what is longer than there may be.
    pub fn did(&mut self) -> Vec<Told> {
        let all = std::mem::take(&mut self.solver().did);
        match self.paths {
            Paths::Visit => all.into_iter().flat_map(all_of).collect(),
            Paths::All => Vec::new(),
        }
    }

    /// The attacks that ran their programs, since this was asked last.
    pub fn findings(&mut self) -> Vec<Finding> {
        std::mem::take(&mut self.solver().findings)
    }

    /// The requests that an attacker has a part in, since this was asked last.
    pub fn attacked(&mut self) -> Vec<Attacked> {
        std::mem::take(&mut self.solver().attacked)
    }

    /// See `Explorer::unled`, since this was asked last.
    pub fn unled(&mut self) -> Vec<(u32, bool)> {
        std::mem::take(&mut self.solver().unled)
    }

    /// A font came, or the answer that names one. Whether its next turn is due now and was not before.
    pub fn goes_on(&mut self) -> bool {
        let Some(explorer) = &mut self.explorer else {
            return false;
        };
        let was = self.runs;
        self.runs |= explorer.hears() && self.work > 0;
        self.runs && !was
    }

    /// Says what came of one of its requests.
    pub fn came(&mut self, number: u32, came: Came) {
        self.solver().came(number, came);
        // One that did its work has the answer once it goes on.
        self.runs = self.work > 0;
    }

    /// Says what came of one that has more than one answer, so many milliseconds behind the asking.
    pub fn heard(&mut self, number: u32, comes: Comes, took: f64) {
        self.solver().heard(number, comes, took);
        self.runs = self.work > 0;
    }

    /// Says what the page may know of how the answer to a request came, before that.
    pub fn loaded(&mut self, number: u32, load: Load) {
        self.solver().loaded(number, load);
    }

    /// Says how one that was heard in pieces ended, and how long its body was before its codings.
    pub fn ends(&mut self, number: u32, (how, took): (Ends, f64), length: u64) {
        self.solver().measured(number, length);
        self.heard(number, Comes::Ends(how), took);
    }

    /// How many milliseconds old the page of the person's visit is now, once the zone said how old it was.
    pub fn time(&self) -> Option<f64> {
        let (at, since) = self.told.filter(|_| self.is_visits())?;
        Some(f64::from(at) + since.elapsed().as_secs_f64() * 1000.0)
    }

    /// When the page of the visit is so old.
    pub fn due(&self, at: u32) -> Option<Instant> {
        let (told, since) = self.told.filter(|_| self.is_visits())?;
        let more = Duration::from_millis(at.saturating_sub(told).into());
        since.checked_add(more)
    }

    /// Goes on for as much work and says what came of it, by this time if one is given. What waits behind that.
    pub fn turn(
        &mut self,
        (quantum, time): (u32, Option<f64>),
        say: &mut dyn FnMut(Said),
    ) -> Waits {
        let explorer = self.explorer.as_mut();
        let explorer = explorer.expect("a document runs once enough of it came");
        // The person's clock goes on while the page works.
        if let Some(time) = time {
            explorer.clock(time);
        }
        let waits = explorer.turn(quantum);
        let spent = u32::try_from(explorer.price()).unwrap_or(u32::MAX);
        let of_paths = explorer.of_paths();
        let ended = explorer.ended.drain(..);
        // Nothing of the page runs behind that, so an empty result is none that says something of it.
        let held_up = "the page waits for good for a request that did not leave";
        let gap = |end: &End| end.gap.or((end.waits && end.is_visits).then_some(held_up));
        let alone = |what: &str| (what.to_owned(), String::new());
        let gaps = ended.filter_map(|end| Some((alone(gap(&end)?), end.is_visits)));
        let mut gaps: Vec<_> = gaps.collect();
        // The analysis is not whole there, as at what is not built.
        gaps.extend(explorer.assumed().map(|(what, is_visits)| {
            let taken = "the solver went on with its example of a value that it does not know, and tried no other";
            let taken = taken.to_owned();
            ((taken, what.to_string()), is_visits)
        }));
        // The visit's first.
        gaps.sort_by_key(|(_, is_visits)| !is_visits);
        for ((what, of), is_visits) in gaps {
            if let Some((what, of, on)) = self.gaps.one_of(&what, &of, is_visits) {
                say(Said::Gap(what, of, on));
            }
        }
        // A release run goes on behind what a dev build ends at, so the analysis says that it crossed it.
        for (file, line, message) in renderer_base::check::crossed() {
            if let Some((what, _)) = self.gaps.of(&format!("{message} ({file}:{line})"), false) {
                say(Said::Gap(what, Str::cut(""), On::Page));
            }
        }
        let mut threw = std::mem::take(&mut explorer.threw);
        threw.sort_by_key(|(_, is_visits)| !is_visits);
        for (what, is_visits) in threw {
            if let Some((what, on)) = self.threw.of(&what, is_visits) {
                say(Said::Threw(what, on));
            }
        }
        if !matches!(waits, renderer_solver::Waits::New) {
            // Nothing is on its way that could still seek it.
            for (what, of) in explorer.unsought() {
                if let Some((what, of, _)) = self.gaps.one_of(&what, &of, false) {
                    say(Said::Gap(what, of, On::Page));
                }
            }
        }
        self.work = self.work.saturating_sub(spent);
        self.done += u64::from(spent);
        self.of_paths += of_paths;
        let waits = match waits {
            renderer_solver::Waits::New => Waits::Paths,
            renderer_solver::Waits::Again(tried) => Waits::Searches {
                tried: u32::try_from(tried).expect("texts that were kept in memory"),
            },
            renderer_solver::Waits::Acts(behind) => Waits::Acts {
                behind: u32::try_from(behind).expect("acts that were kept in memory"),
            },
            renderer_solver::Waits::Nothing => Waits::Nothing,
            renderer_solver::Waits::Answers => Waits::Answers,
            renderer_solver::Waits::Full => {
                debug_assert!(self.paths == Paths::All, "a visit has no paths that wait");
                Waits::Memory
            }
            renderer_solver::Waits::Time(at) => Waits::Time {
                at: at.ceil() as u32,
            },
        };
        let is_over = matches!(
            waits,
            Waits::Nothing | Waits::Answers | Waits::Time { .. } | Waits::Memory
        );
        self.runs = self.work > 0 && !is_over;
        waits
    }

    /// Whether the document rests behind a turn that said this, once all that it asked is on its way. One that waits for answers goes on by
    /// itself, but for the visit: the zone has the clock by which something moves in it meanwhile.
    pub fn rests(&mut self, waits: &Waits) -> bool {
        let goes_on = *waits == Waits::Answers && !self.is_visits();
        let rests = !self.runs && (self.work == 0 || !goes_on);
        if rests {
            self.work = 0;
            self.moves = None;
        }
        rests
    }

    /// The window takes another picture of a document, this one or one beside it, from now on, or no more until it says so. Whether its next
    /// turn is due now and was not before.
    pub fn looks(&mut self, beside: Option<Number>, is_on: bool) -> bool {
        // It may be gone by now.
        let number = match beside {
            None => Some(0),
            Some(document) => self.beside.get(&document).map(|of| of.number),
        };
        if let Some((explorer, number)) = self.explorer.as_mut().zip(number) {
            let was = self.runs;
            self.runs |= explorer.looks(number, is_on) && self.work > 0;
            return self.runs && !was;
        }
        false
    }

    /// When something that the person sees of the visit at rest moves, once for each such moment.
    pub fn moves(&mut self) -> Option<u32> {
        let explorer = self.explorer.as_ref()?;
        let rests = !self.runs && self.work == 0;
        let at = explorer.moves_at().filter(|_| rests)?.ceil() as u32;
        (self.moves.replace(at) != Some(at)).then_some(at)
    }
}

/// One of the page that no path is known of.
pub fn gap(what: &str) -> Said {
    let what = Str::new(what).expect("a gap is named in a few words");
    Said::Gap(what, Str::cut(""), On::Page)
}
