//! What the thread of the documents hears, by which alone a visit goes one way and not another: the messages of the zone, the word of the
//! thread that draws, and the time. A program that counts keeps it, and runs the same visit again with nobody around it:
//! testing/native/heard_renderer.rs. Each word is kept with how much work was done and how much was asked before it, and is heard again no
//! sooner than both are so, which holds for a program that takes other turns than the one that kept it.

use crate::Hears;
use apiclient_messages::fonts::File;
use apiclient_messages::{Document as Number, Reader, ToHost, ToRenderer, frame};
use std::cell::Cell;
use std::sync::mpsc::Receiver;

/// Takes the next bytes of what is heard.
pub type Keeps = fn(&[u8]);

const ZONE: u64 = 0;
const LOOKS: u64 = 1;
const TIME: u64 = 2;
const FONT: u64 = 3;

thread_local! {
    /// How many requests this thread asked, and how much about fonts: the zone's words may answer them.
    static ASKED: Cell<[u32; 2]> = const { Cell::new([0; 2]) };
}

/// This thread says it to the zone.
pub fn says(message: &ToHost) {
    let [requests, fonts] = ASKED.get();
    ASKED.set(match message {
        ToHost::Ask { .. } => [requests + 1, fonts],
        ToHost::AskFace { .. } | ToHost::AskFont { .. } => [requests, fonts + 1],
        _ => return,
    });
}

/// These two in one number.
fn asked() -> u64 {
    let [requests, fonts] = ASKED.get().map(u64::from);
    requests << 32 | fonts
}

/// Whether so much was asked by now.
fn is_asked(before: u64) -> bool {
    let halves = |of: u64| [of >> 32, of & u64::from(u32::MAX)];
    let (now, before) = (halves(asked()), halves(before));
    now[0] >= before[0] && now[1] >= before[1]
}

/// Where it comes from.
pub enum Ears {
    Now(Receiver<Hears>, Option<Keeps>),
    Again(Again),
}

/// What was kept, and how much of it was heard again.
pub struct Again {
    all: Vec<u8>,
    at: usize,
    /// The last time of it.
    time: Option<f64>,
}

impl Ears {
    /// The next word, for which it waits where the documents have nothing to do. `done`: how much work they did.
    pub fn next(&mut self, waits: bool, done: u64) -> Option<Hears> {
        let (from, keeps) = match self {
            Ears::Again(again) => return again.next(waits, done),
            Ears::Now(from, keeps) => (from, keeps),
        };
        let next = match waits {
            true => Some(from.recv().expect("the listener ends the process")),
            false => from.try_recv().ok(),
        };
        if let Some((keeps, next)) = keeps.zip(next.as_ref()) {
            let (kind, word) = match next {
                Hears::Zone(message) => (ZONE, frame(message)),
                Hears::Font(file, bytes) => {
                    let head = [file.0, u32::from(bytes.is_some())].map(u32::to_le_bytes);
                    (FONT, [&*head.concat(), bytes.unwrap_or_default()].concat())
                }
                Hears::Looks(document, is_on) => {
                    let word = [document.0, u32::from(*is_on)].map(u32::to_le_bytes);
                    (LOOKS, word.concat())
                }
            };
            put(keeps, (kind, done), &word);
        }
        next
    }

    /// The time, of which `now` is that on this machine's clock.
    pub fn time(&mut self, now: Option<f64>, done: u64) -> Option<f64> {
        match self {
            Ears::Again(again) => {
                again.time_at(done);
                now.and(again.time)
            }
            Ears::Now(_, None) => now,
            Ears::Now(_, Some(keeps)) => {
                let time = now?;
                put(*keeps, (TIME, done), &time.to_le_bytes());
                now
            }
        }
    }
}

fn put(keeps: Keeps, (kind, done): (u64, u64), word: &[u8]) {
    let head = [kind, done, asked(), word.len() as u64];
    keeps(&head.map(u64::to_le_bytes).concat());
    keeps(word);
}

/// Two numbers, and what is behind them.
fn two(word: &[u8]) -> ([u32; 2], &[u8]) {
    let (head, rest) = word.split_at(8);
    let (head, _) = head.as_chunks::<4>();
    ([head[0], head[1]].map(u32::from_le_bytes), rest)
}

impl Again {
    pub fn new(all: Vec<u8>) -> Again {
        Again {
            all,
            at: 0,
            time: None,
        }
    }

    /// The next of what was kept, with its kind, and what was done and asked before it. This program ends behind the last.
    fn first(&self) -> ([u64; 3], &[u8]) {
        let Some((head, rest)) = self.all[self.at..].split_at_checked(32) else {
            std::process::exit(0);
        };
        let (head, _) = head.as_chunks::<8>();
        let [kind, done, asked, length] =
            [0, 1, 2, 3].map(|at: usize| u64::from_le_bytes(head[at]));
        ([kind, done, asked], &rest[..length as usize])
    }

    fn passes(&mut self) {
        self.at += 32 + self.first().1.len();
    }

    /// Takes the times up to this work.
    fn time_at(&mut self, done: u64) {
        while let ([TIME, was, _], word) = self.first()
            && was <= done
        {
            let time = word.as_array().expect("eight bytes");
            self.time = Some(f64::from_le_bytes(*time));
            self.passes();
        }
    }

    fn next(&mut self, waits: bool, done: u64) -> Option<Hears> {
        self.time_at(if waits { u64::MAX } else { done });
        let ([kind, was, before], word) = self.first();
        if !waits && (kind == TIME || was > done || !is_asked(before)) {
            return None;
        }
        let word = match kind {
            ZONE => {
                let mut reader = Reader::default();
                reader.push(word);
                let message: Option<ToRenderer> = reader.take().expect("it was one");
                Hears::Zone(message.expect("it is whole"))
            }
            FONT => {
                let ([file, is_there], bytes) = two(word);
                // The process has it to its end, as it has the machine's.
                let bytes = (is_there != 0).then(|| &*bytes.to_vec().leak());
                Hears::Font(File(file), bytes)
            }
            LOOKS => {
                let ([document, is_on], _) = two(word);
                Hears::Looks(Number(document), is_on != 0)
            }
            kind => panic!("{kind} is none of what is kept"),
        };
        self.passes();
        Some(word)
    }
}
