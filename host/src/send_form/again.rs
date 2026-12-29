//! A request of the Send form made again by the page's own code (docs/spec/tool-output.md): what the person set where the page reads it, what the
//! page computes of that, and what came of asking for it (`solving::composing`).

use apiclient_messages::records::Kind;
use apiclient_view::body::LeafKind;
use apiclient_view::identity::Identity;
use apiclient_view::surface::{ApiRow, BodyContent, MadeBy, RequestOf};
use apiclient_view::unknown::{How, Read, Unknown};
use apiclient_zone::json_fields;

use super::{Field, LineAct, Place, Reply, Request, SendForm, SendView, TYPED, typed_kind};
use crate::plain_words;
use crate::question_words;
use crate::record_detail::{Lines, Tone};
use crate::request_text::RequestText;
use crate::solving::{Composed, Renewed, Set};
use std::collections::HashMap;

/// Where the page's own code stands with the request.
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Again {
    #[default]
    Idle,
    /// The person asked for it, and nobody took that up yet.
    Asked,
    /// By the solver's number of it, and whether the person asked to stop it.
    Runs(u32, bool),
    /// It made the one that the form has. The names of the fields that are others now, beside those that the person set.
    Made(Vec<String>),
    /// It made none that this form can take.
    Not(Box<Not>),
}

/// Why it made none, and whether the person stopped it before.
#[derive(Clone, PartialEq, Debug)]
pub struct Not {
    came: Composed,
    is_stopped: bool,
}

/// What the form asks of whoever has the page.
#[derive(Clone, PartialEq, Debug)]
pub enum Asks {
    /// With what the person set, and what servers answered since to the requests whose replies it has values of.
    Composes(MadeBy, Vec<Set>, Vec<Renewed>),
    Stops(MadeBy, u32),
}

/// Whether one is in the other, or they are one.
fn meets(one: &Read, other: &Read) -> bool {
    let is_in = |of: &Read, whole: &Read| of.path.starts_with(&whole.path);
    one.source == other.source && (is_in(one, other) || is_in(other, one))
}

fn is_one(one: &Read, other: &Read) -> bool {
    one.source == other.source && one.path == other.path
}

/// What a value was read from, and whether it is that, whole. `count`: of how many parts it is.
pub(super) fn reads<'u>(all: impl Iterator<Item = &'u Unknown>, count: usize) -> (Vec<Read>, bool) {
    let reads = Unknown::of(all).reads;
    let is_it = count == 1 && matches!(&reads[..], [read] if read.how != How::Made);
    (reads, is_it)
}

fn kind_of(field: &Field, text: &str) -> Kind {
    if matches!(field.kind, "" | "text") {
        return Kind::Text;
    }
    match typed_kind(text.to_owned()).0 {
        LeafKind::Number => Kind::Number,
        LeafKind::Boolean => Kind::Truth,
        LeafKind::Null => Kind::Null,
        LeafKind::Json => Kind::Json,
        _ => Kind::Text,
    }
}

impl SendForm {
    fn made(&self) -> Option<MadeBy> {
        match &self.request {
            Request::Recorded(of) => of.made,
            Request::Sent { .. } => None,
        }
    }

    /// What the page reads for the request beside what its fields are, a field each. The present cookies are read whatever a person says.
    pub(super) fn others(row: &ApiRow, fields: &[Field]) -> Vec<Field> {
        let mut all: Vec<Field> = Vec::new();
        for read in fields.iter().flat_map(|field| &field.reads) {
            let is_shown = |of: &Field| of.is_read && is_one(&of.reads[0], read);
            let is_known = fields.iter().chain(&all).any(is_shown);
            if row.made.is_none() || is_known || read.source == "document.cookie" {
                continue;
            }
            let name = read.path.last().cloned();
            all.push(Field {
                place: Place::Read,
                part: "read",
                name: name
                    .unwrap_or_else(|| plain_words::short_source(&read.source, &row.partition)),
                from: plain_words::read(&read.source, &read.path, How::Same, &row.partition),
                attacker: plain_words::attackers(
                    &Unknown {
                        reads: vec![read.clone()],
                    },
                    &row.partition,
                ),
                reads: vec![read.clone()],
                is_read: true,
                ..Field::default()
            });
        }
        all
    }

    /// Each field that is the same value of the page's as this one has what the person set there.
    pub(super) fn sets_all(&mut self, k: usize) {
        let of = self.fields[k].clone();
        for field in &mut self.fields {
            if of.is_read && field.is_read && is_one(&field.reads[0], &of.reads[0]) {
                (field.value, field.from) = (of.value.clone(), of.from.clone());
                (field.is_made, field.is_open, field.is_set) = (false, false, true);
            }
        }
    }

    /// What the person set where the page reads it, once each.
    fn set(&self) -> Vec<Set> {
        let mut all: Vec<Set> = Vec::new();
        for field in self.fields.iter().filter(|of| of.is_set && of.is_read) {
            let (read, text) = (&field.reads[0], field.value.as_deref());
            let is_there = |of: &Set| of.source == read.source && of.path == read.path;
            if let Some(text) = text.filter(|_| !all.iter().any(is_there)) {
                all.push(Set {
                    source: read.source.clone(),
                    path: read.path.clone(),
                    kind: kind_of(field, text),
                    text: text.to_owned(),
                });
            }
        }
        all
    }

    /// The names of the fields that the page computes of what the person set, and of those that they set for that.
    fn computed(&self) -> [Vec<&str>; 2] {
        let (mut computed, mut from) = (Vec::new(), Vec::new());
        let set = || self.fields.iter().filter(|of| of.is_set && of.is_read);
        for field in self.fields.iter().filter(|of| !of.is_set) {
            let is_of = |own: &&Field| field.reads.iter().any(|read| meets(read, &own.reads[0]));
            let before = from.len();
            from.extend(set().filter(is_of).map(|own| &own.name[..]));
            if from.len() > before {
                computed.push(&field.name[..]);
            }
        }
        from.sort_unstable();
        from.dedup();
        [computed, from]
    }

    /// The form of the request as the page made it now: what the person set stays theirs. The names of the fields that are others beside those.
    fn again(&self, row: &ApiRow) -> Option<(SendForm, Vec<String>)> {
        let mut row = row.clone();
        if let Request::Recorded(of) = &self.request {
            // It is made of the same record again.
            (row.made, row.identity) = (of.made, of.identity);
            if row.replies.is_empty() {
                row.replies.clone_from(&of.replies);
            }
            if let (Some(BodyContent::Composed(new)), Some(BodyContent::Composed(old))) = (
                row.body.as_mut().map(|of| &mut of.content),
                of.body.as_ref().map(|of| &of.content),
            ) {
                json_fields::lays(new, &json_fields::laid(&old.nodes));
            }
        }
        let mut new = SendForm::new(&row)?;
        let mut others = Vec::new();
        for field in &mut new.fields {
            let is_it = |of: &&Field| (of.part, &of.name) == (field.part, &field.name);
            match self.fields.iter().find(is_it) {
                Some(old) if old.is_set && old.is_read => {
                    TYPED.clone_into(&mut field.from);
                    (field.is_set, field.is_made) = (true, false);
                    if field.place == Place::Read {
                        field.value.clone_from(&old.value);
                    }
                }
                Some(old) if old.value == field.value => {}
                _ => others.push(field.name.clone()),
            }
        }
        Some((new, others))
    }
}

impl SendView {
    /// The word of the button that has the page make it again, or stops that, and whether that comes before the one that sends.
    pub fn composes(&self) -> Option<(&'static str, bool)> {
        self.form.made()?;
        match self.again {
            Again::Asked | Again::Runs(_, true) => None,
            Again::Runs(..) => Some(("Stop", true)),
            _ => Some(("Compose", self.is_set_anew)),
        }
    }

    pub fn presses_compose(&mut self) {
        self.commit();
        self.again = match std::mem::take(&mut self.again) {
            Again::Runs(number, _) => {
                self.stops = self.form.made().map(|of| (of, number));
                Again::Runs(number, true)
            }
            _ => Again::Asked,
        };
    }

    /// What the solver makes for the form, for which nobody waits once that is gone.
    pub fn leaves(&self) -> Option<(MadeBy, u32)> {
        match self.again {
            Again::Runs(number, false) => self.form.made().map(|of| (of, number)),
            _ => None,
        }
    }

    /// `answers`: what came to the person's sends, by their requests.
    pub fn take_asks(&mut self, answers: &HashMap<Identity, Reply>) -> Option<Asks> {
        if let Some((of, number)) = self.stops.take() {
            return Some(Asks::Stops(of, number));
        }
        let of = self.form.made().filter(|_| self.again == Again::Asked)?;
        let renewed = |(_, of): &(String, RequestOf)| {
            let reply = answers.get(&of.row)?.clone();
            let record = of.record;
            Some(Renewed { record, reply })
        };
        let renewed = self.rests_on().iter().filter_map(renewed).collect();
        Some(Asks::Composes(of, self.form.set(), renewed))
    }

    /// The solver makes it under this number, or none does.
    pub fn runs(&mut self, number: Option<u32>) {
        self.is_set_anew = false;
        self.again = match number {
            Some(number) => Again::Runs(number, false),
            None => Again::Not(Box::new(Not {
                came: Composed::Gone,
                is_stopped: false,
            })),
        };
    }

    /// What came of the one of this number. Whether the form waited for that.
    pub fn came(&mut self, number: u32, came: Composed) -> bool {
        let Again::Runs(own, is_stopped) = self.again else {
            return false;
        };
        if own != number {
            return false;
        }
        self.commit();
        let made = match &came {
            Composed::Same(row, _) => self.form.again(row),
            _ => None,
        };
        self.again = match made {
            // What the person set while it ran is not in it.
            Some(_) if self.is_set_anew => Again::Idle,
            Some((form, others)) => {
                self.form = form;
                self.changed();
                Again::Made(others)
            }
            None => Again::Not(Box::new(Not { came, is_stopped })),
        };
        true
    }

    /// The person takes the request that the page asked for in the place of this one.
    pub(super) fn takes_other(&mut self) {
        let Again::Not(of) = &self.again else {
            return;
        };
        if let Composed::Other(row) = &of.came
            && let Some(form) = SendForm::new(row)
        {
            (self.form, self.again) = (form, Again::Idle);
            self.changed();
        }
    }

    /// The request whose reply it waits for.
    pub(super) fn needs(&self) -> Option<Identity> {
        match &self.again {
            Again::Not(of) => match of.came {
                Composed::Ended(needs) => needs.map(|of| of.row),
                _ => None,
            },
            _ => None,
        }
    }

    /// The requests whose replies it has values of, by the names of those.
    pub(super) fn rests_on(&self) -> &[(String, RequestOf)] {
        match &self.form.request {
            Request::Recorded(row) => &row.replies,
            Request::Sent { .. } => &[],
        }
    }

    /// The form where these are what came to the person's sends.
    pub fn answered(self, answers: &HashMap<Identity, Reply>) -> SendView {
        let rests_on = self.rests_on().iter().map(|(_, of)| of.row);
        SendView {
            renewed: rests_on.filter(|of| answers.contains_key(of)).collect(),
            ..self
        }
    }

    /// Those, each to be sent again first: a server may take what it answered once.
    pub(super) fn replies(&self, l: &mut Lines) {
        for (k, (source, of)) in self.rests_on().iter().enumerate() {
            let label = if k == 0 { "has values of" } else { "" };
            let source = plain_words::short_source(source, &self.partition);
            l.acting(label, &source, Tone::Link, Some(LineAct::OpensReply(k)));
            let is_renewed = self.renewed.contains(&of.row);
            let what = match is_renewed {
                true => "sent by you since: Compose takes what it answered",
                false => "where a server takes a value once, send this one again first",
            };
            l.field("", what);
        }
    }

    /// The record whose request it is, if it is one of the solver's.
    pub fn identity(&self) -> Option<Identity> {
        match &self.form.request {
            Request::Recorded(row) => Some(row.identity),
            Request::Sent { .. } => None,
        }
    }

    /// Another one waits for the reply to this.
    pub fn waited_for(self, by: &SendView) -> SendView {
        let text = by.form.request.text();
        SendView {
            waiting: Some(format!("{} {}", text.method, text.address)),
            ..self
        }
    }

    /// The reply that it waited for is there.
    pub fn goes_on(&mut self) {
        self.again = Again::Asked;
    }

    /// What of the request does not fit what the person set, since the page computes it.
    pub(super) fn is_uneven(&self) -> Option<String> {
        self.form.made()?;
        let form = self.as_typed();
        let [computed, from] = form.computed();
        let is_typing = self
            .editing
            .as_ref()
            .is_some_and(|(k, _)| form.fields[*k].is_set);
        if computed.is_empty() || !(self.is_set_anew || is_typing) {
            return None;
        }
        let (computed, from) = (computed.join(", "), from.join(", "));
        Some(format!(
            "The page computes {computed} from {from}: press Compose, and its own code makes the request again."
        ))
    }

    pub(super) fn again_lines(&self, l: &mut Lines) {
        let of = match &self.again {
            Again::Idle => return,
            Again::Asked | Again::Runs(_, false) => {
                l.heading("The page's own code makes the request again");
                return l.field("", "in the solver, which sends nothing");
            }
            Again::Runs(_, true) => return l.heading("Stopping"),
            Again::Made(others) => {
                l.heading("Made again by the page's own code");
                return match others.is_empty() {
                    true => l.field("", "nothing else in it is another"),
                    false => l.field("new with it", &others.join(", ")),
                };
            }
            Again::Not(of) => of,
        };
        l.heading(match of.is_stopped {
            true => "You stopped it",
            false => "The page's own code did not make it again",
        });
        match &of.came {
            Composed::Same(..) => l.field("", "it has a body that cannot be sent from here"),
            Composed::Other(row) => {
                let text = RequestText::new(row);
                let of = format!("{} {}", text.method, text.address);
                l.field("it asks for", &of);
                l.acting("", "take that one", Tone::Link, Some(LineAct::TakesOther));
            }
            Composed::Left(None) => {
                l.field(
                    "",
                    "it goes another way than the one that led to this request",
                );
            }
            Composed::Left(Some(asked)) => {
                l.field(
                    "",
                    "it goes another way than the one that led to this request, since now",
                );
                l.field("", &question_words::said(asked, &self.partition));
            }
            Composed::Ended(None) => l.field("", "it did not come to this request"),
            Composed::Ended(Some(_)) => {
                l.field(
                    "",
                    "it waits for a new reply to another request, which has to be sent first",
                );
                l.acting(
                    "",
                    "send that one first",
                    Tone::Link,
                    Some(LineAct::OpensNeeded),
                );
            }
            Composed::Gone => {
                l.field(
                    "",
                    "the page that it was seen in is not there any more: load it again",
                );
            }
        }
    }
}
