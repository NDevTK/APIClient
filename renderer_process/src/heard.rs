//! What the thread of the documents hears, by which alone a visit goes one way and not another: the messages of the zone, the word of the
//! thread that draws, and the time. A program that counts keeps it, and runs the same visit again with nobody around it:
//! testing/native/heard_renderer.rs.

use crate::{Document, Hears};
use apiclient_messages::{Document as Number, Reader, ToRenderer, frame};
use std::sync::mpsc::Receiver;

/// Takes the next bytes of what is heard.
pub type Keeps = fn(&[u8]);

const NOTHING: u8 = 0;
const ZONE: u8 = 1;
const LOOKS: u8 = 2;
const TIME: u8 = 3;

/// Where it comes from.
pub enum Ears {
    Now(Receiver<Hears>, Option<Keeps>),
    /// What was kept, and how much of it was heard again.
    Again(Vec<u8>, usize),
}

impl Ears {
    /// The next word, for which it waits where the documents have nothing to do.
    pub fn next(&mut self, waits: bool) -> Option<Hears> {
        let (from, keeps) = match self {
            Ears::Again(..) => return self.next_again(waits),
            Ears::Now(from, keeps) => (from, keeps),
        };
        let next = match waits {
            true => Some(from.recv().expect("the listener ends the process")),
            false => from.try_recv().ok(),
        };
        if let Some(keeps) = keeps {
            match &next {
                None => keeps(&[NOTHING]),
                Some(Hears::Zone(message)) => {
                    keeps(&[ZONE]);
                    keeps(&frame(message));
                }
                Some(Hears::Looks(document, is_on)) => {
                    keeps(&[LOOKS, u8::from(*is_on)]);
                    keeps(&document.0.to_le_bytes());
                }
            }
        }
        next
    }

    fn next_again(&mut self, waits: bool) -> Option<Hears> {
        loop {
            let [kind] = self.taken();
            match kind {
                NOTHING if waits => {}
                NOTHING => return None,
                ZONE => {
                    let length: [u8; 4] = self.taken();
                    let own = self.piece(u32::from_le_bytes(length) as usize).to_vec();
                    let mut reader = Reader::default();
                    reader.push(&length);
                    reader.push(&own);
                    let message: Option<ToRenderer> = reader.take().expect("it was one");
                    return Some(Hears::Zone(message.expect("it is whole")));
                }
                LOOKS => {
                    let [is_on] = self.taken();
                    let document = Number(u32::from_le_bytes(self.taken()));
                    return Some(Hears::Looks(document, is_on == 1));
                }
                // This program takes another number of turns than the one that kept it.
                TIME => {
                    self.taken::<8>();
                }
                kind => panic!("{kind} is none of what is kept"),
            }
        }
    }

    /// How many milliseconds old the page of a document is, by the person's clock.
    pub fn time(&mut self, of: &Document<'_>) -> Option<f64> {
        let now = of.time()?;
        match self {
            Ears::Now(_, keeps) => {
                if let Some(keeps) = keeps {
                    keeps(&[TIME]);
                    keeps(&now.to_le_bytes());
                }
                Some(now)
            }
            Ears::Again(all, at) if all.get(*at) == Some(&TIME) => {
                *at += 1;
                Some(f64::from_le_bytes(self.taken()))
            }
            // It stands until the next one.
            Ears::Again(..) => None,
        }
    }

    fn taken<const N: usize>(&mut self) -> [u8; N] {
        *self.piece(N).as_array().expect("as many as were asked for")
    }

    /// The next bytes of what was kept, behind which this program ends.
    fn piece(&mut self, length: usize) -> &[u8] {
        let Ears::Again(all, at) = self else {
            unreachable!("only what was kept is taken");
        };
        let from = *at;
        *at += length;
        match all.get(from..*at) {
            Some(piece) => piece,
            None => std::process::exit(0),
        }
    }
}
