//! A document that the zone sent, and what the solver says of it in the zone's terms.

use crate::visit::{Found, did};
use apiclient_messages::records::Long;
use apiclient_messages::visit::Opens;
use apiclient_messages::{
    Document as Number, Finding, List, Sink, Source, Step, Str, ToHost, Waits,
};
use renderer_faces::Shared;
use renderer_html::Decoder;
use renderer_js::store::Store;
use renderer_solver::record::{Record, Sighting};
use renderer_solver::{Ask, Came, Explorer};
use std::collections::HashSet;

enum State<'s> {
    /// What it finds comes, as so many bytes of an `Opens` so far.
    Opening(Vec<u8>),
    /// Its bytes come, as the text that they are so far.
    Loading {
        opens: Box<Opens>,
        decoder: Decoder,
        markup: String,
    },
    Solving(Box<Explorer<'s>>),
}

pub struct Document<'s> {
    /// It rests once this is done.
    pub work: u32,
    state: State<'s>,
    /// How many of the solver's findings were said.
    said: usize,
    gaps: HashSet<&'static str>,
    threw: HashSet<Str<256>>,
    /// Whether its next turn is due: it has its bytes, work left, and more to do than to wait for the zone.
    pub runs: bool,
}

/// What is said of a document, before its number.
pub enum Said {
    Found(Finding),
    Gap(Str<256>),
    Threw(Str<256>),
}

impl Said {
    pub fn of(self, document: Number) -> ToHost {
        match self {
            Said::Found(finding) => ToHost::Found { document, finding },
            Said::Gap(what) => ToHost::Gap { document, what },
            Said::Threw(what) => ToHost::Threw { document, what },
        }
    }
}

impl<'s> Document<'s> {
    pub fn new(work: u32) -> Document<'s> {
        Document {
            work,
            state: State::Opening(Vec::new()),
            said: 0,
            gaps: HashSet::new(),
            threw: HashSet::new(),
            runs: false,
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
                decoder: Decoder::default(),
                markup: String::new(),
            };
        }
    }

    /// Takes the next bytes, and begins once they are the last.
    ///
    /// Residual: every document is read as UTF-8. HTML §13.2.3.2 "Determining the character encoding" comes with a decoder for
    /// each encoding; until then a page in another shows U+FFFD where its letters are beyond ASCII.
    pub fn body(&mut self, store: &'s Store, faces: &Shared, bytes: &[u8], last: bool) {
        let State::Loading {
            opens,
            decoder,
            markup,
        } = &mut self.state
        else {
            panic!("bytes of a document came before what it finds, or behind its last");
        };
        for text in decoder.decode(bytes, last) {
            markup.push_str(&text.to_string());
        }
        if last {
            let mut explorer = Explorer::new(store, markup, &Found::new(opens).visit());
            explorer.measures_with(Box::new(faces.clone()));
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

    /// The document at rest goes on for as much work.
    pub fn solve(&mut self, work: u32) {
        self.work = work;
        self.runs = true;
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
        (records, std::mem::take(&mut solver.sightings))
    }

    /// What the page did on the visit since this was asked last, in its order, none for what is longer than there may be.
    pub fn did(&mut self) -> Vec<Option<Long>> {
        let all = std::mem::take(&mut self.solver().did);
        all.into_iter().map(did).collect()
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

    /// Says what came of one of them.
    pub fn came(&mut self, number: u32, came: Came) {
        self.solver().came(number, came);
        // One that did its work has the answer once it goes on.
        self.runs = self.work > 0;
    }

    /// Goes on for as much work and says what came of it. What waits behind that.
    pub fn turn(&mut self, quantum: u32, say: &mut dyn FnMut(Said)) -> Waits {
        let State::Solving(explorer) = &mut self.state else {
            panic!("a document runs before all of its bytes came");
        };
        let waits = explorer.turn(quantum);
        for finding in &explorer.findings[self.said..] {
            say(said(finding));
        }
        self.said = explorer.findings.len();
        for end in explorer.ended.drain(..) {
            if let Some(what) = end.gap.filter(|what| self.gaps.insert(what)) {
                say(gap(what));
            }
        }
        for what in explorer.assumed() {
            // The analysis is not whole there, as at what is not built.
            if self.gaps.insert(what) {
                say(gap(&format!(
                    "an unknown was taken for the text it held: {what}"
                )));
            }
        }
        for what in explorer.threw() {
            let what = Str::cut(&what);
            if self.threw.insert(what.clone()) {
                say(Said::Threw(what));
            }
        }
        self.work = self.work.saturating_sub(quantum);
        let waits = match waits {
            renderer_solver::Waits::New => Waits::Paths,
            renderer_solver::Waits::Again(tried) => Waits::Searches {
                tried: u32::try_from(tried).expect("texts that were kept in memory"),
            },
            renderer_solver::Waits::Nothing => Waits::Nothing,
            renderer_solver::Waits::Answers => Waits::Answers,
        };
        self.runs = self.work > 0 && !matches!(waits, Waits::Nothing | Waits::Answers);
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

pub fn gap(what: &str) -> Said {
    Said::Gap(Str::new(what).expect("a gap is named in a few words"))
}

/// Residual: a finding whose texts are longer than a message lets them be is said as a gap. They travel as shared memory once
/// requests, whose bodies need that too, are built; until then the zone has a gap of that name in the finding's place.
fn said(finding: &renderer_solver::Finding) -> Said {
    let sink = match finding.sink {
        renderer_solver::Sink::DocumentWrite => Sink::DocumentWrite,
        renderer_solver::Sink::InnerHtml => Sink::InnerHtml,
        renderer_solver::Sink::OuterHtml => Sink::OuterHtml,
        renderer_solver::Sink::InsertAdjacentHtml => Sink::InsertAdjacentHtml,
    };
    let step = |(source, text): &(String, String)| {
        let source = match &source[..] {
            "window.name" => Source::Name,
            "location.hash" => Source::Fragment,
            "location.search" => Source::Query,
            source => panic!("an attacker sets no source {source}"),
        };
        let text = Str::new(text)?;
        Some(Step { source, text })
    };
    let steps: Option<Vec<_>> = finding.steps.iter().map(step).collect();
    match steps {
        None => gap("a finding whose texts are longer than a message"),
        Some(steps) => Said::Found(Finding {
            sink,
            steps: List::new(steps).expect("a page has three sources that an attacker sets"),
            not_asked: finding.not_asked,
        }),
    }
}
