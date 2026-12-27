//! A document that the zone sent, and what the solver says of it in the zone's terms.

use crate::images::{Asked, Files};
use crate::visit::{Found, Told, did, done, filled};
use apiclient_messages::visit::{Content, Input, Opens};
use apiclient_messages::{Document as Number, On, Paths, Str, ToHost, Waits};
use renderer_faces::Shared;
use renderer_html::Decoder;
use renderer_js::store::Store;
use renderer_solver::record::{Record, Sighting};
use renderer_solver::{Ask, Came, Explorer, Picture};
use renderer_solver::{Comes, Finding};
use std::collections::HashMap;
use std::sync::Arc;

enum State<'s> {
    /// What it finds comes, as so many bytes of an `Opens` so far.
    Opening(Vec<u8>),
    /// Its bytes come, as the text that they are so far, or as they are where they are a picture.
    Loading {
        opens: Box<Opens>,
        decoder: Decoder,
        markup: String,
        file: Vec<u8>,
    },
    Solving(Box<Explorer<'s>>),
}

pub struct Document<'s> {
    /// Which of its paths run here.
    paths: Paths,
    /// How many bytes its paths may take.
    memory: usize,
    /// It rests once this is done.
    pub work: u32,
    state: State<'s>,
    gaps: Known,
    threw: Known,
    /// So many bytes of the next `Content` came.
    content: Vec<u8>,
    /// How many inputs it was given.
    pub inputs: u32,
    /// Whether its next turn is due: it has its bytes, work left, and more to do than to wait for the zone.
    pub runs: bool,
    /// How much work it did.
    pub done: u64,
}

/// What is said of a document, before its number.
pub enum Said {
    Gap(Str<256>, On),
    Threw(Str<256>, On),
}

/// What was said already, and whether of the visit.
#[derive(Default)]
struct Known(HashMap<Str<256>, bool>);

impl Known {
    /// What is to be said of it now, if anything.
    fn of(&mut self, what: &str, is_visits: bool) -> Option<(Str<256>, On)> {
        let what = Str::cut(what);
        let on = match self.0.insert(what.clone(), is_visits) {
            None if is_visits => On::Visit,
            None => On::Other,
            Some(false) if is_visits => On::VisitToo,
            Some(was) => {
                self.0.insert(what, was);
                return None;
            }
        };
        Some((what, on))
    }
}

impl Said {
    pub fn of(self, document: Number) -> ToHost {
        match self {
            Said::Gap(what, on) => ToHost::Gap { document, what, on },
            Said::Threw(what, on) => ToHost::Threw { document, what, on },
        }
    }
}

impl<'s> Document<'s> {
    pub fn new(paths: Paths, work: u32, memory: usize) -> Document<'s> {
        Document {
            paths,
            memory,
            work,
            state: State::Opening(Vec::new()),
            gaps: Known::default(),
            threw: Known::default(),
            content: Vec::new(),
            inputs: 0,
            runs: false,
            done: 0,
        }
    }

    /// Takes the next bytes of what it finds.
    pub fn opens(&mut self, bytes: &[u8], last: bool) {
        let State::Opening(all) = &mut self.state else {
            panic!("what a document finds came behind its last part");
        };
        all.extend_from_slice(bytes);
        if last {
            let opens = Opens::of(all).expect("the zone says what a document finds");
            self.state = State::Loading {
                opens: Box::new(opens),
                decoder: Decoder::past_mark(),
                markup: String::new(),
                file: Vec::new(),
            };
        }
    }

    /// Takes the next bytes, and begins once they are the last.
    ///
    /// Residual: every document is read as UTF-8. HTML §13.2.3.2 "Determining the character encoding" comes with a decoder for
    /// each encoding; until then a page in another shows U+FFFD where its letters are beyond ASCII.
    pub fn body(
        &mut self,
        store: &'s Store,
        (faces, files): (&Shared, &Arc<Files>),
        bytes: &[u8],
        last: bool,
    ) {
        let State::Loading {
            opens,
            decoder,
            markup,
            file,
        } = &mut self.state
        else {
            panic!("bytes of a document came before what it finds, or behind its last");
        };
        if mime_sniff::Comes::of(&opens.kind) == Some(mime_sniff::Comes::Picture) {
            file.extend_from_slice(bytes);
        } else {
            for text in decoder.decode(bytes, last) {
                markup.push_str(&text.to_string());
            }
        }
        if last {
            let is_visit = self.paths == Paths::Visit;
            let found = Found::new(opens, file);
            let mut explorer = Explorer::within(self.memory, store, markup, &found.visit(is_visit));
            explorer.measures_with(Box::new(faces.clone()));
            let files = files.clone();
            explorer.reads_images_with(Box::new(Asked(files)));
            if is_visit {
                explorer.paints_with(faces.clone());
            }
            self.state = State::Solving(Box::new(explorer));
            self.runs = true;
        }
    }

    fn solver(&mut self) -> &mut Explorer<'s> {
        let State::Solving(explorer) = &mut self.state else {
            panic!("a document runs before all of its bytes came");
        };
        explorer
    }

    pub fn is_visits(&self) -> bool {
        self.paths == Paths::Visit
    }

    pub fn is_painting(&self) -> bool {
        matches!(&self.state, State::Solving(explorer) if explorer.is_painting())
    }

    /// Goes on with the picture of the visit. The next one once it is whole, with what was left out of it said, and when the page was so.
    pub fn paint(
        &mut self,
        quantum: u32,
        say: &mut dyn FnMut(Said),
    ) -> Option<(u32, Box<Picture>)> {
        let State::Solving(explorer) = &mut self.state else {
            return None;
        };
        let (at, picture) = explorer.paint(quantum)?;
        for what in &picture.painted.gaps {
            if let Some((what, on)) = self.gaps.of(what, true) {
                say(Said::Gap(what, on));
            }
        }
        Some((at as u32, Box::new(picture)))
    }

    /// The document at rest goes on for as much work, so many milliseconds after the page began.
    ///
    /// Its paths may take `memory` bytes from now on. A person's visit has one path, which is not to be made again.
    pub fn solve(&mut self, work: u32, memory: usize, at: u32) {
        if self.paths == Paths::All {
            self.solver().limit(memory);
        }
        self.solver().clock(at.into());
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

    /// The person does this now. The document goes on with it once it has work.
    pub fn person(&mut self, at: u32, input: &Input) {
        self.does(at, done(input));
    }

    fn does(&mut self, at: u32, input: renderer_solver::Input) {
        self.inputs += 1;
        self.solver().does(at.into(), input);
        self.runs = self.work > 0;
    }

    /// How many milliseconds old the page is on the visit, by its own clock.
    pub fn visit_at(&mut self) -> u32 {
        self.solver().visit_at() as u32
    }

    /// The requests that its paths made since this was asked last.
    pub fn asks(&mut self) -> Vec<Ask> {
        self.solver().asks()
    }

    /// What the solver says of the requests that the paths made, since this was asked last: records, and records again with other
    /// texts.
    pub fn records(&mut self) -> (Vec<Record>, Vec<Sighting>) {
        let solver = self.solver();
        let records = std::mem::take(&mut solver.records);
        let sightings = std::mem::take(&mut solver.sightings);
        match self.paths {
            Paths::Visit => (Vec::new(), Vec::new()),
            Paths::All => (records, sightings),
        }
    }

    /// What the page did on the visit since this was asked last, in its order, none for what is longer than there may be.
    pub fn did(&mut self) -> Vec<Told> {
        let all = std::mem::take(&mut self.solver().did);
        match self.paths {
            Paths::Visit => all.into_iter().map(did).collect(),
            Paths::All => Vec::new(),
        }
    }

    /// The attacks that ran their programs, since this was asked last.
    pub fn findings(&mut self) -> Vec<Finding> {
        std::mem::take(&mut self.solver().findings)
    }

    /// A font came, or the answer that names one. Whether its next turn is due now and was not before.
    pub fn goes_on(&mut self) -> bool {
        let State::Solving(explorer) = &mut self.state else {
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

    /// Goes on for as much work and says what came of it. What waits behind that.
    pub fn turn(&mut self, quantum: u32, say: &mut dyn FnMut(Said)) -> Waits {
        let State::Solving(explorer) = &mut self.state else {
            panic!("a document runs before all of its bytes came");
        };
        let waits = explorer.turn(quantum);
        let spent = u32::try_from(explorer.price()).unwrap_or(u32::MAX);
        let ended = explorer.ended.drain(..);
        let gaps = ended.filter_map(|end| Some((end.gap?.to_owned(), end.is_visits)));
        let mut gaps: Vec<_> = gaps.collect();
        // The analysis is not whole there, as at what is not built.
        gaps.extend(explorer.assumed().map(|(what, is_visits)| {
            let what = format!("an unknown was taken for the text it held: {what}");
            (what, is_visits)
        }));
        // The visit's first.
        gaps.sort_by_key(|(_, is_visits)| !is_visits);
        for (what, is_visits) in gaps {
            if let Some((what, on)) = self.gaps.of(&what, is_visits) {
                say(Said::Gap(what, on));
            }
        }
        // A release run goes on behind what a dev build ends at, so the analysis says that it crossed it.
        for (file, line, message) in renderer_base::check::crossed() {
            if let Some((what, _)) = self.gaps.of(&format!("{message} ({file}:{line})"), false) {
                say(Said::Gap(what, On::Page));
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
            for what in explorer.unsought() {
                if let Some((what, _)) = self.gaps.of(&what, false) {
                    say(Said::Gap(what, On::Page));
                }
            }
        }
        self.work = self.work.saturating_sub(spent);
        self.done += u64::from(spent);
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
            renderer_solver::Waits::Full => Waits::Memory,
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

    /// Whether the document rests behind a turn that said this, once all that it asked is on its way.
    pub fn rests(&mut self, waits: &Waits) -> bool {
        let rests = !self.runs && (self.work == 0 || *waits != Waits::Answers);
        if rests {
            self.work = 0;
        }
        rests
    }
}

/// One of the page that no path is known of.
pub fn gap(what: &str) -> Said {
    let what = Str::new(what).expect("a gap is named in a few words");
    Said::Gap(what, On::Page)
}
