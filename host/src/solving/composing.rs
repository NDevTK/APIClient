//! A request that a page's own code makes again with what a person set (messages/src/records.rs, `Compose`). The page's solver answers with a
//! record and can send nothing: what goes out is the person's act, with what the zone has for the document that it speaks as.

use apiclient_messages::records::{Compose, ComposeInput, Kind, Record};
use apiclient_messages::{Document, List, Str, ToRenderer, Waits};
use apiclient_view::asked::Question;
use apiclient_view::identity::Identity;
use apiclient_view::surface::{ApiRow, MadeBy};
use std::time::{SystemTime, UNIX_EPOCH};

use super::questions::Told;
use super::{PageId, Solving, State, Visited, Who, Worker, random, rows};
use crate::fetch::DocumentRecord;

/// What a person sets.
#[expect(
    dead_code,
    reason = "the Send form says it, whose next diff has the fields"
)]
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Set {
    /// `Read::source` and `Read::path` of what the value was read from.
    pub source: String,
    pub path: Vec<String>,
    /// Of what kind it is in the JSON there.
    pub kind: Kind,
    pub text: String,
}

/// What came of it.
#[derive(Clone, PartialEq, Debug)]
pub enum Composed {
    /// The request as the page's code makes it with that, and the numbers of its texts (`Record::runs`) that are others than the record's.
    Same(Box<ApiRow>, Vec<u32>),
    /// The page asked for this in its place.
    Other(Box<ApiRow>),
    /// The path ended, or was stopped, before it came there: it answered this question otherwise than the path of the record did.
    Left(Option<Question>),
    /// The same, and it left at no question. The record whose reply it needs anew, if it waited for one: that request is to be sent first.
    Ended(Option<Identity>),
    /// The solver of the page is not there any more, or not what the record was made of.
    Gone,
}

/// RFC 6901 §3 "Syntax": what `rows::way` reads.
fn pointer(way: &[String]) -> String {
    let names = way
        .iter()
        .flat_map(|name| ["/".to_owned(), name.replace('~', "~0").replace('/', "~1")]);
    names.collect()
}

/// `None` where one of them is longer than a message may be.
fn message((number, record): (u32, u32), set: &[Set], cookies: Vec<String>) -> Option<Compose> {
    let input = |of: &Set| {
        let path = (!of.path.is_empty()).then(|| Str::new(pointer(&of.path)));
        Some(ComposeInput {
            source: Str::new(&of.source)?,
            path: match path {
                Some(path) => Some(path?),
                None => None,
            },
            kind: of.kind.clone(),
            text: Str::new(&of.text)?,
        })
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.expect("a clock behind 1970").as_millis();
    Some(Compose {
        number,
        record,
        inputs: List::new(set.iter().map(input).collect::<Option<Vec<_>>>()?)?,
        time: now.try_into().expect("fewer than 2^64"),
        seed: random(),
        cookies: List::new(
            cookies
                .into_iter()
                .map(Str::new)
                .collect::<Option<Vec<_>>>()?,
        )?,
    })
}

impl Solving {
    /// Has the page's own code make the request of a row again, with what the person set, the present time and cookies and other random
    /// numbers. `cookies`: what the zone's store has for a script of the document. What comes of it is a `Said::Composed` of the number that
    /// this returns. None where the solver of the page is gone.
    #[expect(
        dead_code,
        reason = "the Send form asks for it, whose next diff has the fields"
    )]
    pub fn composes(
        &mut self,
        of: &MadeBy,
        set: &[Set],
        cookies: impl FnOnce(&DocumentRecord) -> Vec<String>,
    ) -> Option<u32> {
        let page = self.pages.get_mut(&PageId(of.page))?;
        let solver = page.solver.as_mut();
        let solver = solver.filter(|solver| solver.state != State::Ends)?;
        let document = Document(of.document);
        self.composes += 1;
        let number = self.composes;
        let cookies = cookies(solver.record(document, &page.document));
        let compose = message((number, of.record), set, cookies)?;
        solver.composes.insert(number);
        solver.renderer.composes(document, &compose);
        if let State::Rests(_) = solver.state {
            solver.state = State::Rests(Waits::Paths);
        }
        Some(number)
    }

    /// The person waits no more for the request of this number. It comes with what is known by then, as one that ended does.
    #[expect(
        dead_code,
        reason = "the Send form asks for it, whose next diff has the fields"
    )]
    pub fn stops_composing(&mut self, of: &MadeBy, number: u32) {
        let page = self.pages.get_mut(&PageId(of.page));
        let solver = page.and_then(|page| page.solver.as_mut());
        let is_its =
            |solver: &&mut Worker| solver.state != State::Ends && solver.composes.contains(&number);
        if let Some(solver) = solver.filter(is_its) {
            solver.renderer.say(&ToRenderer::ComposeStops {
                document: Document(of.document),
                number,
            });
        }
    }
}

impl Visited {
    /// The row of a record, which its solver can be asked to make again.
    pub(super) fn said_by(
        &mut self,
        who: Who,
        document: Document,
        record: &Record,
        mut row: ApiRow,
    ) -> Box<ApiRow> {
        row.made = Some(MadeBy {
            page: who.page.0,
            document: document.0,
            record: record.number,
        });
        let solver = self.worker(who.is_visits).as_mut();
        let told = &mut solver.expect("it said the record").told;
        told.entry(document)
            .or_default()
            .row(record.number, row.identity);
        Box::new(row)
    }

    /// What the solver says came of the request of this number. None where it was not to make one.
    pub(super) fn composed(
        &mut self,
        document: Document,
        number: u32,
        end: &apiclient_messages::records::Composed,
    ) -> Option<Composed> {
        use apiclient_messages::records::Composed as Of;
        let solver = self.solver.as_mut()?;
        if !solver.composes.remove(&number) {
            return None;
        }
        let none = Told::default();
        let told = self.solver.as_ref()?.told.get(&document).unwrap_or(&none);
        let row = |record| Box::new(self.solved(|of| rows::record(of, record, None, told)));
        Some(match end {
            Of::Same { record, changed } => Composed::Same(row(record), changed.to_vec()),
            Of::Other { record } => Composed::Other(row(record)),
            Of::Left { question } => {
                let trail = told.trail(*question);
                Composed::Left(trail.questions().next().cloned())
            }
            Of::Ended { needs } => Composed::Ended(needs.and_then(|of| told.row_of(of))),
            Of::Gone => Composed::Gone,
        })
    }
}
