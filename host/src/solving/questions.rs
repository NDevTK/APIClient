//! What a renderer says that the paths of a document were asked (messages/src/records.rs, `Question`), as what the panel shows of a record.
//! Each text and each question stands once, and the conversation judged that none is named that was not said.

use apiclient_messages::List;
use apiclient_messages::records::{self, Attacked, Class, Hole, Kept, Named, Record, Why};
use apiclient_view::asked::{At, From, Question, Trail, What, Words};
use apiclient_view::identity::Identity;
use apiclient_view::unknown::How;
use std::collections::HashMap;
use std::sync::Arc;

use super::rows::way;

/// So many parts of a text are told apart that a question is about. The person reads what it was read from and not each letter.
const PARTS: usize = 16;

#[derive(Default)]
pub struct Told {
    texts: Vec<Arc<str>>,
    /// Up to each question, by its number.
    trails: Vec<Trail>,
    /// The records of which more may be said, by their numbers: something better in the place of what stands there, or a run of an attacker's.
    records: HashMap<u32, Record>,
    runs: HashMap<u32, Attacked>,
    /// What each record is known as.
    rows: HashMap<u32, Identity>,
}

impl Told {
    pub fn record(&mut self, of: &Record) {
        let mut holes = of.holes.iter();
        let is_open = holes.any(|hole| !matches!(hole.why, Why::Elsewhere { .. }));
        let mut sources = of.sources.iter();
        let has_attackers = sources.any(|of| matches!(of.class, Class::Attacker | Class::Address));
        if is_open || of.given == 0 && has_attackers {
            self.records.insert(of.number, of.clone());
        }
    }

    pub fn row(&mut self, record: u32, is: Identity) {
        self.rows.insert(record, is);
    }

    pub fn row_of(&self, record: u32) -> Option<Identity> {
        self.rows.get(&record).copied()
    }

    /// The record with this in the hole.
    pub fn better(&mut self, record: u32, hole: Hole) -> Option<&Record> {
        let of = self.records.get_mut(&record)?;
        let mut all: Vec<Hole> = of.holes.iter().cloned().collect();
        let at = all.iter().position(|of| of.run == hole.run)?;
        all[at] = hole;
        of.holes = List::new(all)?;
        Some(of)
    }

    /// The record of which this is a run.
    pub fn attacked(&mut self, record: u32, run: Attacked) -> Option<&Record> {
        let of = self.records.get(&record)?;
        self.runs.insert(record, run);
        Some(of)
    }

    pub fn run_of(&self, record: u32) -> Option<&Attacked> {
        self.runs.get(&record)
    }

    pub fn text(&mut self, of: &Named) {
        self.texts.push((&*of.text).into());
    }

    pub fn question(&mut self, of: &records::Question) {
        let question = Question {
            of: self.sources(of),
            example: self.example(of),
            what: self.what(&of.what),
            yes: of.yes,
            is_given: of.given,
        };
        let next = self.trail(of.before).with(question);
        self.trails.push(next);
    }

    /// The questions up to the one of this number.
    pub fn trail(&self, last: Option<u32>) -> Trail {
        last.map_or(Trail::default(), |last| self.trails[last as usize].clone())
    }

    fn words(&self, of: &records::Words) -> Words {
        let behind = of.behind.as_ref();
        Words {
            begin: of.begin.to_string(),
            length: of.length,
            behind: behind.map(|behind| self.texts[behind.text as usize].clone()),
        }
    }

    fn sources(&self, of: &records::Question) -> Vec<From> {
        let places = of.of.iter().take(PARTS).flat_map(|part| part.from.iter());
        let mut all: Vec<From> = Vec::new();
        for place in places {
            let from = From {
                source: of.sources[place.source as usize].to_string(),
                path: place.path.as_deref().map(way).unwrap_or_default(),
                how: how(&place.kept),
            };
            if !all.contains(&from) {
                all.push(from);
            }
        }
        all
    }

    /// The text that was asked about. One of several parts is put together as far as its parts are short.
    fn example(&self, of: &records::Question) -> Option<Words> {
        if let [one] = &of.of[..] {
            return one.text.as_ref().map(|text| self.words(text));
        }
        let mut all = Words {
            begin: String::new(),
            length: 0,
            behind: None,
        };
        let mut is_cut = false;
        for (at, part) in of.of.iter().enumerate() {
            let text = part.text.as_ref()?;
            is_cut |= at >= PARTS;
            if !is_cut {
                all.begin.push_str(&text.begin);
                is_cut = text.length as usize > text.begin.encode_utf16().count();
            }
            all.length = all.length.saturating_add(text.length);
        }
        Some(all)
    }

    fn what(&self, of: &records::What) -> What {
        match of {
            records::What::Equals { text } => What::Equals(self.words(text)),
            records::What::Has { text, at } => {
                let at = match at {
                    records::At::Somewhere => At::Somewhere,
                    records::At::Start => At::Start,
                    records::At::End => At::End,
                };
                What::Has(self.words(text), at)
            }
            records::What::Length { least, most } => What::Length(*least, *most),
            records::What::Number {
                least,
                most,
                with_least,
                with_most,
            } => What::Number([((*least).into(), *with_least), ((*most).into(), *with_most)]),
            records::What::Matches { pattern, flags } => {
                What::Matches(self.words(pattern), flags.to_string())
            }
            records::What::Json => What::Json,
            records::What::Other { text } => What::Other(text.to_string()),
        }
    }
}

pub fn how(of: &Kept) -> How {
    match of {
        Kept::Same => How::Same,
        Kept::Decoded => How::Decoded,
        Kept::Made => How::Made,
    }
}
