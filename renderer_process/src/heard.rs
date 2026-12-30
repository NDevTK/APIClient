//! What the thread of the documents hears, by which alone a visit goes one way and not another: the messages of the zone, the word of the
//! thread that draws, and the time. A program that counts keeps it, and runs the same visit again with nobody around it:
//! testing/native/heard_renderer.rs. Each word is kept with how much work was done before it, and is heard again no sooner. An answer
//! goes to who asks the same, whatever its number is: another program takes other turns, and asks in another order.

use crate::Hears;
use apiclient_messages::films::Times;
use apiclient_messages::fonts::File;
use apiclient_messages::{Document as Number, Reader, ToHost, ToRenderer, frame};
use renderer_page::FilmPicture;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::mpsc::Receiver;

/// Takes the next bytes of what is heard.
pub type Keeps = fn(&[u8]);

const ZONE: u64 = 0;
const LOOKS: u64 = 1;
const TIME: u64 = 2;
const FONT: u64 = 3;
const FILM: u64 = 5;
/// What this thread asked: of which kind, its number, and its words.
const ASKED: u64 = 4;

/// The kinds of what is asked, each with numbers of its own.
const REQUEST: u32 = 0;
const FACE: u32 = 1;
const FILE: u32 = 2;

/// The words of a question of a kind, and how many of the same were before it.
type Question = (u32, String, usize);

/// What this thread asked, by which number.
#[derive(Default)]
struct Asks {
    numbers: HashMap<Question, u32>,
    keeps: Option<Keeps>,
}

thread_local! {
    /// None in a renderer that the host runs.
    static ASKS: RefCell<Option<Asks>> = const { RefCell::new(None) };
}

/// This thread says it to the zone.
pub fn says(message: &ToHost) {
    ASKS.with_borrow_mut(|asks| {
        let Some(asks) = asks else { return };
        let (kind, number, words) = match message {
            ToHost::Ask {
                request,
                method,
                address,
                ..
            } => (REQUEST, request.0, format!("{method:?} {address:?}")),
            ToHost::AskFace { ask, question } => (FACE, *ask, format!("{question:?}")),
            ToHost::AskFont { file } => (FILE, file.0, format!("{file:?}")),
            _ => return,
        };
        if let Some(keeps) = asks.keeps {
            let head = [kind, number].map(u32::to_le_bytes).concat();
            put(keeps, (ASKED, 0), &[&head, words.as_bytes()].concat());
        }
        let question = nth((kind, words, 0), |of| asks.numbers.contains_key(of));
        asks.numbers.insert(question, number);
    });
}

/// The question behind those of the same words that were before it.
fn nth(mut question: Question, is_there: impl Fn(&Question) -> bool) -> Question {
    while is_there(&question) {
        question.2 += 1;
    }
    question
}

/// Where it comes from.
pub enum Ears {
    Now(Receiver<Hears>, Option<Keeps>),
    Again(Again),
}

/// The next of what was kept.
enum Word {
    Time(f64),
    /// With the question that it answers.
    Heard(Box<Hears>, Option<Question>),
}

/// What was kept and was not heard again yet.
pub struct Again {
    /// Each with how much work was done before it.
    all: VecDeque<(u64, Word)>,
    /// What came to a question that this program has not asked yet.
    early: VecDeque<(Question, Hears)>,
    /// How many questions this thread had asked when none of those was among them.
    looked: usize,
    /// The last time of it.
    time: Option<f64>,
    /// What the last `Solve` gave: a document, work and memory.
    given: Option<(Number, u32, u64)>,
}

impl Ears {
    pub fn now(from: Receiver<Hears>, keeps: Option<Keeps>) -> Ears {
        ASKS.set(keeps.map(|_| Asks {
            keeps,
            ..Asks::default()
        }));
        Ears::Now(from, keeps)
    }

    /// The next word, for which it waits where the documents have nothing to do. `done`: how much work their paths did.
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
                Hears::FilmPicture(document, of, pixels) => {
                    let ([low, high], [width, height]) = (halves(of.at), of.size);
                    let film = [of.film, document.0];
                    let head = [low, high, width as u32, height as u32, film[0], film[1]];
                    let (times, pixels) = pixels.as_ref().map(|of| (of.0, &of.1)).unzip();
                    // One that is ends behind the film's beginning.
                    let times = times.map_or([0; 4], |of: Times| {
                        let [[a, b], [c, d]] = [of.begins, of.ends].map(halves);
                        [a, b, c, d]
                    });
                    let head = [&head[..], &times].concat();
                    let head = head.iter().flat_map(|of| of.to_le_bytes());
                    let pixels = pixels.into_iter().flatten().flatten().copied();
                    (FILM, head.chain(pixels).collect())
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
                while again.takes_time(done) {}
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
    let head = [kind, done, word.len() as u64];
    keeps(&head.map(u64::to_le_bytes).concat());
    keeps(word);
}

/// The lower half of a number and the upper one.
fn halves(of: u64) -> [u32; 2] {
    [of as u32, (of >> 32) as u32]
}

/// Two numbers, and what is behind them.
fn two(word: &[u8]) -> ([u32; 2], &[u8]) {
    let (head, rest) = word.split_at(8);
    let (head, _) = head.as_chunks::<4>();
    ([head[0], head[1]].map(u32::from_le_bytes), rest)
}

/// The kind and the number of the question that a message answers.
fn answers(message: &mut ToRenderer) -> Option<(u32, &mut u32)> {
    match message {
        ToRenderer::Answered { request, .. }
        | ToRenderer::AnswerHeader { request, .. }
        | ToRenderer::AnswerBytes { request, .. }
        | ToRenderer::Ended { request, .. }
        | ToRenderer::FrameIs { request, .. }
        | ToRenderer::FrameLoaded { request, .. }
        | ToRenderer::Socket { request, .. }
        | ToRenderer::Stream { request, .. }
        | ToRenderer::Loaded { request, .. }
        | ToRenderer::Violates { request, .. } => Some((REQUEST, &mut request.0)),
        ToRenderer::Face { ask, .. } => Some((FACE, ask)),
        _ => None,
    }
}

/// The word again, to who asked the question in this program, if it did.
fn to_who_asked(question: &Question, word: &mut Hears) -> bool {
    let number = ASKS.with_borrow(|asks| {
        let asks = asks.as_ref().expect("this program runs a visit again");
        asks.numbers.get(question).copied()
    });
    if let (Some(number), Hears::Zone(message)) = (number, word) {
        *answers(message).expect("it answers a question").1 = number;
    }
    number.is_some()
}

impl Again {
    pub fn new(kept: &[u8]) -> Again {
        ASKS.set(Some(Asks::default()));
        let (mut all, mut rest) = (VecDeque::new(), kept);
        let (mut asked, mut questions) = (HashMap::new(), HashSet::new());
        while let Some((head, behind)) = rest.split_at_checked(24) {
            let (head, _) = head.as_chunks::<8>();
            let [kind, done, length] = [0, 1, 2].map(|at: usize| u64::from_le_bytes(head[at]));
            let (word, behind) = behind.split_at(length as usize);
            rest = behind;
            let word = match kind {
                TIME => {
                    let time = word.as_array().expect("eight bytes");
                    Word::Time(f64::from_le_bytes(*time))
                }
                ZONE => {
                    let mut reader = Reader::default();
                    reader.push(word);
                    let message: Option<ToRenderer> = reader.take().expect("it was one");
                    let mut message = message.expect("it is whole");
                    let of = answers(&mut message).map(|(kind, number)| (kind, *number));
                    let question = of.map(|of| Question::clone(&asked[&of]));
                    Word::Heard(Box::new(Hears::Zone(message)), question)
                }
                FONT => {
                    let ([file, is_there], bytes) = two(word);
                    // The process has it to its end, as it has the machine's.
                    let bytes = (is_there != 0).then(|| &*bytes.to_vec().leak());
                    let question = asked[&(FILE, file)].clone();
                    Word::Heard(Box::new(Hears::Font(File(file), bytes)), Some(question))
                }
                FILM => {
                    let whole = |[low, high]: [u32; 2]| u64::from(high) << 32 | u64::from(low);
                    let (at, rest) = two(word);
                    let (size, rest) = two(rest);
                    let ([film, document], rest) = two(rest);
                    let (begins, rest) = two(rest);
                    let (ends, bytes) = two(rest);
                    let of = FilmPicture {
                        film,
                        at: whole(at),
                        size: size.map(|side| side as i32),
                    };
                    let [begins, ends] = [begins, ends].map(whole);
                    let times = Times { begins, ends };
                    let pixels = || (times, bytes.as_chunks::<4>().0.to_vec());
                    let pixels = (ends != 0).then(pixels);
                    let heard = Hears::FilmPicture(Number(document), of, pixels);
                    Word::Heard(Box::new(heard), None)
                }
                LOOKS => {
                    let ([document, is_on], _) = two(word);
                    Word::Heard(Box::new(Hears::Looks(Number(document), is_on != 0)), None)
                }
                ASKED => {
                    let (of, words) = two(word);
                    let words = String::from_utf8(words.to_vec()).expect("it was a text");
                    let question = nth((of[0], words, 0), |of| questions.contains(of));
                    questions.insert(question.clone());
                    asked.insert((of[0], of[1]), question);
                    continue;
                }
                kind => panic!("{kind} is none of what is kept"),
            };
            all.push_back((done, word));
        }
        Again {
            all,
            early: VecDeque::new(),
            looked: 0,
            time: None,
            given: None,
        }
    }

    /// Takes the time that is next, if that was before so much work.
    fn takes_time(&mut self, done: u64) -> bool {
        let is_so = |of: &mut (u64, Word)| of.0 <= done && matches!(of.1, Word::Time(_));
        match self.all.pop_front_if(is_so) {
            Some((_, Word::Time(time))) => {
                self.time = Some(time);
                true
            }
            _ => false,
        }
    }

    /// Whether what is heard next is no answer to what this program has still to ask.
    fn is_due(&mut self) -> bool {
        let mut heard = self.all.iter_mut().filter_map(|(_, word)| match word {
            Word::Heard(word, question) => Some((&mut **word, question)),
            Word::Time(_) => None,
        });
        let next = heard.next();
        next.is_none_or(|(word, question)| {
            question
                .as_ref()
                .is_none_or(|question| to_who_asked(question, word))
        })
    }

    /// The document that rests goes on at the time that is next, as the zone has it where it waits for one: this program rests where the other
    /// did not.
    fn wakes(&mut self) -> Option<Hears> {
        let (document, work, memory) = self.given?;
        self.takes_time(u64::MAX).then(|| {
            Hears::Zone(ToRenderer::Solve {
                document,
                work,
                memory,
                at: self.time.unwrap_or_default() as u32,
            })
        })
    }

    /// The program ends behind the last.
    fn next(&mut self, waits: bool, done: u64) -> Option<Hears> {
        loop {
            let asked = |(question, word): &mut (Question, Hears)| to_who_asked(question, word);
            let count = ASKS.with_borrow(|asks| asks.as_ref().map_or(0, |asks| asks.numbers.len()));
            if count != self.looked {
                if let Some(at) = self.early.iter_mut().position(asked) {
                    return self.early.remove(at).map(|(_, word)| word);
                }
                self.looked = count;
            }
            if waits
                && !self.is_due()
                && let Some(own) = self.wakes()
            {
                return Some(own);
            }
            while self.takes_time(if waits { u64::MAX } else { done }) {}
            let is_next = |of: &mut (u64, Word)| waits || of.0 <= done;
            let Some((_, word)) = self.all.pop_front_if(is_next) else {
                if self.all.is_empty() {
                    let unasked = self.early.iter().map(|(question, _)| question);
                    let unasked: BTreeSet<_> = unasked.collect();
                    eprintln!(
                        "{} questions were not asked again: {unasked:?}",
                        unasked.len()
                    );
                    std::process::exit(0);
                }
                return None;
            };
            match word {
                Word::Heard(word, question) => {
                    let mut word = *word;
                    if let Some(question) = question
                        && !to_who_asked(&question, &mut word)
                    {
                        self.early.push_back((question, word));
                        continue;
                    }
                    if let Hears::Zone(ToRenderer::Solve {
                        document,
                        work,
                        memory,
                        ..
                    }) = &word
                    {
                        self.given = Some((*document, *work, *memory));
                    }
                    return Some(word);
                }
                Word::Time(_) => unreachable!("every time before it was taken"),
            }
        }
    }
}
