//! Runs the worlds a script's questions lead to.
//!
//! What waits stands in a queue and is taken in turn for a quantum of work: a world, or a search for a text that leads one.
//! Behind all of it come the searches for an arm to which two texts have not led: `h.slice(-1) === 'ab'` finds a longer text
//! each time, and no fact says that none leads there.
//! That order is a placeholder for the scheduler's (docs/spec/scheduler.md).

use crate::act::{Next, Stands};
use crate::attack::{Attack, Finding, Sites};
use crate::attacked::{Attacked, Attacks};
use crate::compose::{Composed, Recipe};
use crate::fact::{Fact, Held, Learned, Outside, Said, Step, Wanted, said};
use crate::filled::{Bases, Filled};
use crate::gone::{Gone, Laned};
use crate::kept::{Kept, Visitor};
use crate::network::{Ahead, Given, Left, MADE, Made, Marks, Network, Requests, TOLD_AT, Then};
use crate::person::Person;
use crate::pictures::Pictures;
use crate::plan::Plan;
use crate::queue::{BESIDE, Queue, Rank, To, Turn};
use crate::record::{self, Better, Record};
use crate::recorder::Recorder;
use crate::rounds::Rounds;
use crate::shorter::Asks;
use crate::sources::{Read, Source};
use crate::stand::{Parts, Replay, Stand, drifts};
use crate::stands::{self, Examples};
use crate::station::{Station, Stations};
use crate::told::Told;
use crate::trail::{self, Trail};
use crate::uncalled::Uncalled;
use crate::way::{Acting, Answered, Later, Leap, Mark, Round, Way};
use renderer_base::{Text, Work, json};
use renderer_heap::{Heap, Root, Value, World};
use renderer_js::assumed::words;
use renderer_js::closures::Walks;
use renderer_js::interpret::Rest as Script;
use renderer_js::object::Row;
use renderer_js::spot::is_of_code;
use renderer_js::store::{Name, Store};
use renderer_js::unknown::{Holds, Question};
use renderer_js::{Reading, interpret, machine, pattern, text};
use renderer_page::source::{
    Class, OPENER, STATUS, TYPED, is_beside, is_path, replied_to, source as source_of, wishes,
};
use renderer_page::{Faces, Noted, Offers, Pages, ReadsImage, Rest, Says, Visit};
use renderer_regexp::{Match, Outcome, Program};
use renderer_string_domain::{Alphabet, Answer, Search, Test};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::task::Poll;

/// A path that waits.
pub(crate) struct Waiting {
    pub stand: Stand,
    /// The first question whose other answer is this path's to seek: those before are another's.
    pub(crate) from: u32,
    /// Where in the code the other was asked those, for a path that goes back behind some. From the first on that is asked at another
    /// place all are this path's: a text that makes other structures may lead the page past some.
    pub(crate) others: Trail<Answered>,
    pub aim: Option<Aim>,
    pub rank: Rank,
}

/// The turn that a path is in, which goes on in as many calls of [`Explorer::turn`] as it rests in: see [`Work::rested`].
/// Where it needs something of the machine's, as a font, all others wait with it: the next that asks finds it there, and no path may tell.
#[derive(Default)]
struct Begun {
    /// The path, between two of them.
    path: Option<Box<Waiting>>,
    /// What is left of its work, and what it did.
    left: u32,
    spent: u64,
    /// It rested in it.
    is_on: bool,
    /// It rests until something is heard: see [`Explorer::hears`].
    is_outside: bool,
    /// As [`Here`] has them.
    brings: bool,
    ticks: bool,
    /// Where it was asked something.
    asked: HashSet<Vec<(u32, u32)>>,
    /// The text that it evaluates next, as far as that is read.
    reading: Option<Reading>,
}

/// The work of a piece of a text that is read between two looks at what else there is to do. The path paid for the text as it asked.
pub(crate) const READS: u32 = 8_192;

impl Waiting {
    /// A path that goes on from where it stands, and seeks the other answers of what it is asked from now on.
    pub fn at(stand: Stand) -> Waiting {
        Waiting {
            from: stand.way.questions(),
            stand,
            others: Trail::default(),
            aim: None,
            rank: Rank::default(),
        }
    }
}

/// Where an arm was asked for first: the path, its other side, and the fact that tells them apart.
struct First {
    path: Rc<Way>,
    arm: Rc<Way>,
    last: Learned,
}

/// Why a text was given: the path is to come to the question numbered so with these answers, and to have this one there by
/// itself. Where it does not, the arm runs with the answer given to it, if it has not yet.
pub(crate) struct Aim {
    question: u32,
    before: Trail<Answered>,
    answer: bool,
    /// Whether the path that was asked there was given no answer.
    free: bool,
    /// The texts that were tried for it, those of values in JSON beside what they made.
    tried: Vec<(Name, Text)>,
    /// The path was asked the question at each round of a loop, so that a text is sought that is twice as far as what it asks for: a page that goes round
    /// for each unit of a text asks once at each round, and every text that is found has the page do all rounds again.
    is_far: bool,
    /// How many paths they led.
    led: usize,
    /// The last text is of this source alone, and the text that is compared has others in it, which are sought where the path is asked for it.
    half: Option<Name>,
    pub arm: Option<Box<Waiting>>,
    first: Option<Rc<First>>,
    mark: Mark,
    /// The path is to run this program instead of coming to a question.
    attack: Option<Attack>,
    rank: Rank,
    /// The path is only to find the text, and is one like any other with it, whose questions are new behind so many.
    fills: Option<u32>,
    /// How many made up replies the path had that it is led after.
    pub made: u32,
    /// The path is to ask for this with fewer steps, and nothing else.
    pub asks: Option<Asks>,
}

impl Seek {
    /// Lets the worlds go that are kept for it.
    pub fn let_go(&mut self) {
        self.of.let_go();
        self.arm.let_go();
        self.aim.let_go();
    }
}

impl Aim {
    /// To run a program.
    pub fn attack(attack: Attack) -> Aim {
        Aim {
            question: u32::MAX,
            before: Trail::default(),
            answer: true,
            free: true,
            tried: Vec::new(),
            is_far: false,
            led: 0,
            half: None,
            arm: None,
            first: None,
            mark: Mark::default(),
            rank: attack.rank.clone(),
            attack: Some(attack),
            fills: None,
            made: 0,
            asks: None,
        }
    }

    /// To ask for something with fewer steps.
    pub fn to_ask(asks: Asks, rank: Rank) -> Aim {
        Aim {
            asks: Some(asks),
            fills: None,
            rank,
            ..Aim::fill(&Way::default())
        }
    }

    /// To go on with the text from there.
    pub fn fill(of: &Way) -> Aim {
        Aim {
            question: u32::MAX,
            before: Trail::default(),
            answer: true,
            free: true,
            tried: Vec::new(),
            is_far: false,
            led: 0,
            half: None,
            arm: None,
            first: None,
            mark: Mark::default(),
            attack: None,
            rank: Rank::default(),
            fills: Some(of.questions()),
            made: of.made.len(),
            asks: None,
        }
    }

    /// Lets the worlds go that are kept for it.
    pub fn let_go(&mut self) {
        if let Some(arm) = &mut self.arm {
            arm.stand.let_go();
        }
        if let Some(first) = &self.first {
            first.path.let_go();
        }
    }

    /// Whether the text that was found answers the question of the aim by itself, where the page asks this one in its place or none: JSON
    /// with the value that was sought there, of which the page need not ask what it is.
    fn is_answered_without(&self, asks: Option<&Learned>) -> bool {
        let Some(Learned::Value(sought)) = self.first.as_ref().map(|first| &first.last) else {
            return false;
        };
        let is_it = |of: &Wanted| of.held.name == sought.held.name && of.what == sought.what;
        !matches!(asks, Some(Learned::Value(of)) if is_it(of))
    }

    fn has_tried(&self, source: Name, text: &Text) -> bool {
        self.tried
            .iter()
            .any(|tried| tried.0 == source && tried.1 == *text)
    }
}

/// A search for the text that leads to an arm, a part of it at a time.
pub(crate) struct Seek {
    /// For the plan's next part, from its first turn on: it is as large as all that the path was asked, and most of those that
    /// wait have had none.
    search: Option<Search>,
    plan: Plan,
    /// What the plan's source holds, with the parts that were found.
    held: Text,
    /// What is sought where the plan's text is not found, the last first.
    otherwise: Otherwise,
    /// The path that goes back, and the arm whose answers are sought.
    of: Rc<Way>,
    arm: Rc<Way>,
    aim: Aim,
}

/// The other side of a question, as it is until its first turn: what the rest is made of again. Most of them wait for long.
pub(crate) struct Side {
    /// The path that was asked, as it was then, and its world there.
    pub from: Rc<Way>,
    root: Root,
    printed: Vec<String>,
    pub answer: bool,
    likely: Option<bool>,
    last: Option<Learned>,
    pub rank: Rank,
}

/// What is left to be sought for a fact: plans for one of its sources, the last first, and the sources that none was made for yet. A text
/// that is made of all of a reply has thousands.
#[derive(Default)]
struct Otherwise {
    plans: Vec<Plan>,
    sources: Vec<Name>,
    /// Behind all those, the sources whose own part is sought by itself: see [`Plan::half`].
    halves: Vec<Name>,
    last: Option<Fact>,
    /// As [`Aim`] has it.
    is_far: bool,
}

pub(crate) enum Item {
    World(Box<Waiting>),
    Side(Box<Side>),
    Seek(Box<Seek>),
    /// Its next text is to be sought.
    Attack(Box<Attack>),
    /// A path or a side without what it was made of.
    Gone(Box<Gone>),
    /// Several sides of one path without theirs, of which the first has its turn next.
    Rounds(Box<Rounds>),
    /// What stands in the place of one while that goes.
    None,
}

impl Item {
    pub fn lane(&self) -> Laned {
        match self {
            Item::World(path) => Laned::of(&path.stand.way),
            Item::Side(side) => Laned::beside(&side.from),
            Item::Seek(seek) => Laned::beside(&seek.of),
            Item::Attack(attack) => Laned {
                steps: attack.count_acts(),
                repeats: 0,
                is_visits_with_acts: false,
                has_items: false,
            },
            Item::Gone(gone) => gone.lane,
            Item::Rounds(all) => all.side().lane,
            Item::None => unreachable!("it is there but while it goes"),
        }
    }

    /// Whether it is on the way to a proof.
    pub fn is_attack(&self) -> bool {
        let aim = match self {
            Item::World(path) => path.aim.as_ref(),
            Item::Side(_) | Item::Rounds(_) => return false,
            Item::Gone(gone) => gone.aim.as_deref(),
            Item::None => unreachable!("it is there but while it goes"),
            Item::Seek(seek) => Some(&seek.aim),
            Item::Attack(_) => return true,
        };
        aim.is_some_and(|aim| aim.attack.is_some())
    }

    pub fn rank(&self) -> &Rank {
        match self {
            Item::World(path) => &path.rank,
            Item::Side(side) => &side.rank,
            Item::Seek(seek) => &seek.aim.rank,
            Item::Attack(attack) => &attack.rank,
            Item::Gone(gone) => &gone.rank,
            Item::Rounds(all) => all.rank(),
            Item::None => unreachable!("it is there but while it goes"),
        }
    }

    pub fn rank_mut(&mut self) -> &mut Rank {
        match self {
            Item::World(path) => &mut path.rank,
            Item::Side(side) => &mut side.rank,
            Item::Seek(seek) => &mut seek.aim.rank,
            Item::Attack(attack) => &mut attack.rank,
            Item::Gone(gone) => &mut gone.rank,
            Item::Rounds(_) => unreachable!("each has its own"),
            Item::None => unreachable!("it is there but while it goes"),
        }
    }
}

/// Those of them that a click causes.
const CLICKS: [&str; 6] = [
    "click",
    "mousedown",
    "mouseup",
    "pointerdown",
    "pointerup",
    "submit",
];

/// Those that are caused by who fills a field.
const FILLS: [&str; 9] = [
    "beforeinput",
    "blur",
    "change",
    "focus",
    "focusin",
    "input",
    "keydown",
    "keypress",
    "keyup",
];

/// The events that nothing but a person causes.
const ACTS: [&str; 34] = [
    "auxclick",
    "beforeinput",
    "blur",
    "change",
    "click",
    "contextmenu",
    "copy",
    "cut",
    "dblclick",
    "dragover",
    "dragstart",
    "drop",
    "focus",
    "focusin",
    "input",
    "keydown",
    "keypress",
    "keyup",
    "mousedown",
    "mouseenter",
    "mousemove",
    "mouseover",
    "mouseup",
    "paste",
    "pointerdown",
    "pointermove",
    "pointerup",
    "reset",
    "scroll",
    "submit",
    "touchend",
    "touchmove",
    "touchstart",
    "wheel",
];

/// See [`Explorer::within`].
const SHARE: usize = 8;

/// How many steps along the trails of paths each unit of work pays for, and how many are free.
const STEPS: u64 = 8;
const FREE_STEPS: u64 = 100_000;

/// How many turns the visit has for one of all other paths until its page stands: docs/scheduler-policy.md.
const BEFORE_IT_STANDS: u32 = 15;

/// The wall between a page that is apart and who opens it.
///
/// Residual. Not covered: a page that has it in a frame, where the policy does not count. The next diff builds: a run of the page as a frame
/// of the attacker's, with the cookies and the storage of a third party, where its headers let it be one. Absence shows as: this text
/// beside a page that another site can frame.
const APART: &str = "Cross-Origin-Opener-Policy keeps from another site that opens the page, and none was tried that has it in a frame";

/// What ends a path that takes all the memory there is, with nothing left that could be let go.
pub const NO_ROOM: &str = "more memory than there is for all paths together";

/// How a path ended.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct End {
    /// What it printed.
    pub printed: Vec<String>,
    /// What each source it read held, by the source's name, where [`Explorer::tells_held`].
    pub held: Vec<(String, String)>,
    /// How many answers it was given that its own operations do not give for these texts. A path with none is one that a page
    /// runs which finds these texts.
    pub given: u32,
    /// How many of its scripts threw what nothing caught.
    pub thrown: u32,
    /// What it needed that is not built, where it went on no further.
    pub gap: Option<&'static str>,
    /// Whether it is the path that a visit takes: see [`Here::is_visits`].
    pub is_visits: bool,
    /// What it did with an unknown as if it were the text at hand, unasked: see [`Explorer::assumed`].
    pub assumed: Vec<&'static str>,
    /// Whether it waits for the answer to a request that did not leave.
    pub waits: bool,
}

/// What the page did that who shows it has to know of.
#[derive(Clone, PartialEq, Debug)]
pub enum Did {
    /// In its document.
    Here(Noted),
    Left(Left),
    /// With the socket of the request of this number: a message, or a reason, of these bytes.
    Says {
        number: u32,
        says: Says,
        bytes: Vec<u8>,
    },
    /// It read so many more bytes of the answer to the request of this number.
    Took {
        number: u32,
        bytes: u32,
    },
}

/// What came of the other answers.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Counts {
    /// A text led the page there.
    pub solved: u32,
    /// No text leads there: the arm was not run.
    pub proven: u32,
    /// A text was found and the page went another way with it.
    pub strayed: u32,
    /// The arm ran with its answer given: no text was sought or found, or not in time.
    pub given: u32,
    /// How many units of the work were those of paths whose worlds had gone, on their way to where they had stood.
    pub again: u64,
    /// How many were those of paths that heard at their end what the visit heard of other renderers, and how many times one did: see told.rs.
    pub heard: [u64; 2],
}

/// How far the path of the visit is: until it stands nobody does anything to the page, and what it asks for then is not known.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VisitIs {
    /// It has work.
    Goes,
    /// For the answer to the request at this place: see [`Ask::number`](crate::Ask::number).
    Waits(u32),
    /// Somebody could do something to the loaded page, behind so much work of all paths.
    Stood(u64),
}

/// What still waits.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Waits {
    Nothing,
    /// The moment at which a path goes on by itself, in milliseconds since the page began: see [`Explorer::clock`].
    Time(f64),
    /// Nothing but searches for arms that ran with their answers given, after so many texts that led elsewhere.
    Again(usize),
    /// The answers to requests that were said, or what all paths share, and what waits beside these is no more than searches.
    Answers,
    /// Nothing but paths that do one more thing to the page, behind so many that were done.
    Acts(usize),
    /// Whatever it is, it goes on no more: what is known of the paths takes all the memory that there is for it.
    Full,
    New,
}

pub struct Explorer<'s> {
    pub(crate) store: &'s Store,
    pub(crate) pages: Pages<'s>,
    pub(crate) world: World,
    pub(crate) walks: Walks,
    /// The empty world that stands where a path runs while none does.
    empty: Option<Root>,
    pub(crate) heap: Arc<Heap>,
    /// How many bytes all that is counted may take: see [`Explorer::limit`].
    pub(crate) most: usize,
    /// Whether the worlds take more than they may with all gone that can be made again.
    is_short: bool,
    /// The page before its first step.
    first: Option<Root>,
    /// The path that a visit of the page takes, where it can go on, and whether it had the last turn. It has a share of them, which
    /// docs/scheduler-policy.md states: a script of it that never ends holds no other path.
    pub(crate) visit: Option<Box<Waiting>>,
    had_visit: bool,
    begun: Begun,
    /// Has what is made again wherever it is gone let go before each turn, which no record, no order of paths and no count of work may tell.
    #[cfg(debug_assertions)]
    pub forgets: bool,
    /// How many turns in a row it had.
    visits: u32,
    /// How many questions were asked, each on the paths that it parts counted once: the number of the last.
    last_question: u32,
    /// How many turns others had since, and how much work the visit had done when it last came to code or to a request that no path had.
    others: u64,
    brought: u64,
    /// Whether somebody could do something on the visit's page once it was loaded.
    pub(crate) has_stood: bool,
    /// Where the path of the visit is on its way there.
    pub visit_is: VisitIs,
    /// Where the visit's page waited for its own clock and brought nothing new since: how much work it had, as [`Queue::now`] counts it.
    idles: Option<u64>,
    /// How many requests differ in no more than their queries, headers and bodies, by the rest: see `is_another`.
    pub(crate) asked_of: HashMap<Name, u32>,
    spent: u64,
    /// How much of it the visit's pictures were.
    painted: u64,
    /// How many arms a text has led to that ran, or waited, with their answers given.
    marked: u32,
    /// The work of all turns, and how far trails were walked in them.
    pub(crate) worked: u64,
    pub(crate) walked: u64,
    /// How many records this turn went through.
    pub(crate) looked: u64,
    /// The most that one did, for the functions and the values that a world has: the thread does nothing else meanwhile.
    pub longest: u64,
    pub(crate) queue: Queue,
    /// The scripts that came to the visit and are read before its page has them: see [`Explorer::reads_ahead`].
    pub(crate) ahead: VecDeque<Ahead>,
    /// The work that these have before the next turn of the page, which is as much as its last one took.
    pub(crate) ahead_first: u64,
    pub(crate) again: VecDeque<Box<Seek>>,
    /// See `Visit::is_apart`, and whether the page reads the name of its window.
    pub(crate) is_apart: bool,
    reads_name: bool,
    /// Whether a message was posted to the page.
    pub(crate) has_posted: bool,
    /// The scope of the service worker that is solved, if one is.
    pub(crate) scope: Option<String>,
    /// Whether the person clicked.
    pub(crate) has_clicked: bool,
    pub(crate) has_filled: bool,
    /// The elements that do something where they are clicked and that nobody can click.
    pub(crate) unreached: BTreeSet<String>,
    /// The patterns of what the person gives a field, by its source, as the first read of it has them.
    entries: HashMap<Name, Vec<Arc<Program>>>,
    /// Those that somebody can, on some path.
    pub(crate) reached: BTreeSet<String>,
    /// The paths that rest until what all of them share has more in it: see [`Explorer::hears`].
    pub(crate) outside: Vec<Waiting>,
    /// How often something came.
    heard: u32,
    pub(crate) told: Told,
    pub ended: Vec<End>,
    /// Whether an [`End`] has the texts of its sources: a path of a long loop has as many as it went round, and many part from one such.
    pub tells_held: bool,
    /// Units of work beside the steps of the page, for the texts that were copied for a side of a question.
    copied: u64,
    pub counts: Counts,
    /// How many units of the work went into searches for texts, and of these into those for a program's.
    pub sought: (u64, u64),
    /// The functions of the page that some path called, by the numbers of their codes.
    pub called: HashSet<u32>,
    /// Those of which a world was seen to have them while nothing had called them, those of them that wait to be called, and whether the next has
    /// its place in the queue.
    pub(crate) known: HashSet<u32>,
    pub(crate) uncalled: Uncalled,
    /// How many requests scripts of the page made in this turn that no path had made.
    pub(crate) asked_new: u64,
    /// The functions, by the numbers of their codes, that a path with no call of ours was in as a turn of it ended.
    /// That no path had its code before says less: calls that nobody makes come to most functions, with arguments that say nothing.
    entered: HashSet<u32>,
    /// Whether it calls such ones, which who drives it may do without.
    pub calls_uncalled: bool,
    /// When a world is looked through for more, by `worked`.
    pub(crate) walks_at: u64,
    pub findings: Vec<Finding>,
    /// How many attacks were made, whose programs call `alert` with their numbers.
    pub attacks: i32,
    pub(crate) sites: Sites,
    /// The requests that an attacker has a part in, each once.
    pub attacked: Vec<Attacked>,
    /// The records that the page asks for with nothing of an attacker's: as it is opened, or as the person does something there, which is said of each.
    pub unled: Vec<(u32, bool)>,
    pub(crate) attacks_on: Attacks,
    /// The address of the page on the visit.
    pub(crate) address: String,
    /// The types of the events that the page listens for.
    listens: HashSet<Name>,
    /// What all paths assumed, and what the visit's did.
    assumed: [u64; 2],
    /// What scripts threw that nothing caught and no listener canceled, and whether each did on the visit's path. Who tells of it takes
    /// it out.
    pub threw: Vec<(String, bool)>,
    pub(crate) kept: Kept,
    pub(crate) stations: Stations,
    /// The path that has its turn is on its way to where it stood.
    is_way_back: bool,
    /// It was of a path that heard another renderer at its end.
    is_hearing: bool,
    pub(crate) network: Network,
    /// The requests that the paths made, whether they left or not, each once. Who reads them takes them out.
    pub records: Vec<Record>,
    /// What the controls offer that sources are given in, as they were seen last.
    pub(crate) offers: HashMap<Name, Offers>,
    /// What may stand better in the holes of records that were said before.
    pub better: Vec<Better>,
    pub(crate) examples: Examples,
    pub(crate) filled: Filled,
    /// What each record was made of, by its number.
    pub(crate) recipes: HashMap<u32, Rc<Recipe>>,
    /// The paths that make a request again, which a person waits for: see [`Explorer::next_composing`].
    pub(crate) composing: VecDeque<Box<Waiting>>,
    pub(crate) had_composing: bool,
    /// What came of them, each by the number that it was asked for with.
    pub composed: Vec<(u32, Composed)>,
    /// The questions that the records name, each behind the one before it.
    pub questions: Vec<record::Question>,
    /// What the page did, in its order, on the path that is the visit: the one of neither of `Marks`, as it goes the first time.
    /// Each with the milliseconds since the page began, by its own clock. Who shows the page takes them out.
    pub did: Vec<(f64, Did)>,
    pub(crate) recorder: Recorder,
    pub(crate) pictures: Option<Pictures>,
    /// When the visit rested last.
    pub(crate) visit_at: f64,
    /// See [`Explorer::clock`].
    pub(crate) gone: f64,
    /// Where the visit is the one path: who has it before them, and nobody else does anything to the page.
    pub(crate) person: Option<Person>,
}

impl<'s> Explorer<'s> {
    /// Explores a document that finds this on the visit, with the memory of a renderer on a small machine.
    pub fn new(store: &'s Store, markup: &str, visit: &Visit<'_>) -> Explorer<'s> {
        Explorer::within(8 << 30, store, markup, visit)
    }

    /// The same within so many bytes, which are all that the program may take: one in [`SHARE`] of them is for what the system's allocator loses
    /// between what it gave out, a tenth where that was looked at.
    pub fn within(most: usize, store: &'s Store, markup: &str, visit: &Visit<'_>) -> Explorer<'s> {
        Explorer::with(most, store, Some(markup), visit)
    }

    /// The same of a document whose text comes: see [`Explorer::reads`].
    pub fn in_pieces(most: usize, store: &'s Store, visit: &Visit<'_>) -> Explorer<'s> {
        Explorer::with(most, store, None, visit)
    }

    fn with(
        most: usize,
        store: &'s Store,
        markup: Option<&str>,
        visit: &Visit<'_>,
    ) -> Explorer<'s> {
        if !visit.is_plain {
            store.asks_constants();
        }
        let mut pages = Pages::new(store);
        let of = &mut pages.interpreter;
        (of.start, of.seed) = (
            visit.time.unwrap_or(of.start),
            visit.seed.unwrap_or(of.seed),
        );
        pages.interpreter.asks_sources = true;
        pages.asks_writes = true;
        let most = most / SHARE * (SHARE - 1);
        let heap = renderer_page::heap(most);
        let mut world = World::new(&heap);
        let empty = world.fork();
        pages.open(&mut world, visit);
        if let Some(markup) = markup {
            pages.feed_visit(&mut world, visit, markup);
        }
        let kept = world.fork();
        let root = world.switch(empty);
        let address = visit.sources.iter().find(|of| of.0 == "location.href");
        let address = address.map_or(String::new(), |of| of.1.to_owned());
        let mut examples = Examples::default();
        examples.bases = Bases::of(&address);
        if !visit.is_plain {
            examples.begins(visit);
        }
        let mut network = Network::new();
        let mut way = Way::default();
        way.requests = match markup {
            Some(_) => Requests::start(None),
            None => network.page(&address, pages.interpreter.start),
        };
        let first = Waiting {
            stand: Stand::at(root, way),
            from: 0,
            others: Trail::default(),
            aim: None,
            rank: Rank::default(),
        };
        Explorer {
            store,
            pages,
            world,
            walks: Walks::default(),
            empty: None,
            heap,
            most,
            is_short: false,
            first: Some(kept),
            visit: Some(first.into()),
            had_visit: false,
            begun: Begun::default(),
            #[cfg(debug_assertions)]
            forgets: false,
            visits: 0,
            others: 0,
            last_question: 0,
            brought: 0,
            has_stood: false,
            visit_is: VisitIs::Goes,
            idles: None,
            asked_of: HashMap::new(),
            spent: 0,
            painted: 0,
            worked: 0,
            walked: 0,
            looked: 0,
            longest: 0,
            marked: 0,
            queue: Queue::default(),
            ahead: VecDeque::new(),
            ahead_first: 0,
            again: VecDeque::new(),
            is_apart: visit.is_apart,
            reads_name: false,
            has_posted: false,
            scope: visit.runs.map(|runs| runs.registration.scope.clone()),
            has_clicked: false,
            has_filled: false,
            unreached: BTreeSet::new(),
            entries: HashMap::new(),
            reached: BTreeSet::new(),
            outside: Vec::new(),
            heard: 0,
            told: Told::default(),
            ended: Vec::new(),
            tells_held: false,
            copied: 0,
            counts: Counts::default(),
            sought: (0, 0),
            called: HashSet::new(),
            known: HashSet::new(),
            uncalled: Uncalled::default(),
            asked_new: 0,
            entered: HashSet::new(),
            calls_uncalled: true,
            walks_at: 0,
            findings: Vec::new(),
            attacks: 0,
            sites: Sites::default(),
            attacked: Vec::new(),
            unled: Vec::new(),
            attacks_on: Attacks::default(),
            address,
            listens: HashSet::new(),
            assumed: [0; 2],
            threw: Vec::new(),
            kept: Kept::default(),
            stations: Stations::default(),
            is_way_back: false,
            is_hearing: false,
            network,
            records: Vec::new(),
            offers: HashMap::new(),
            better: Vec::new(),
            examples,
            filled: Filled::default(),
            questions: Vec::new(),
            did: Vec::new(),
            recorder: Recorder::default(),
            recipes: HashMap::new(),
            composing: VecDeque::new(),
            had_composing: false,
            composed: Vec::new(),
            pictures: None,
            visit_at: 0.0,
            gone: 0.0,
            person: visit.is_plain.then(Person::default),
        }
    }

    /// See [`Pages::reads_images_with`].
    pub fn reads_images_with(&mut self, reads: Box<ReadsImage>) {
        self.pages.reads_images_with(reads);
    }

    /// Gives the pages what their texts are measured with.
    pub fn measures_with(&mut self, faces: Box<dyn Faces + Send>) {
        self.pages.measures_with(faces);
    }

    /// Something came that every path shares, such as a font of the machine's: those that rest for it look once more. Whether there
    /// are any.
    pub fn hears(&mut self) -> bool {
        self.heard = self.heard.wrapping_add(1);
        let waiting = std::mem::take(&mut self.outside);
        let waits = std::mem::take(&mut self.begun.is_outside);
        let is_heard = self.picture_hears() || waits || !waiting.is_empty();
        for path in waiting {
            self.queues(path.into());
        }
        is_heard
    }

    /// What was not sought on the page, in words: where these are any, that nothing was found does not say that there is nothing. Asked
    /// once the explorer rests. Beside each what of the page it is about, where there are several such.
    pub fn unsought(&self) -> Vec<(String, String)> {
        let of = |what: &str, on: String| (what.to_owned(), on);
        let sinks: BTreeSet<&str> = self.open_sinks().collect();
        let sinks = sinks.into_iter().map(|sink| {
            let what = "an attacker's text comes to where a program could run, and none was found that does";
            of(what, sink.to_owned())
        });
        let alone = |what: String| (what, String::new());
        let events = self.listens.iter().filter_map(|kind| {
            let kind = self.store.text(*kind).to_string();
            let waits = |what| format!("{what} had no turn yet, and the page hears it");
            match &kind[..] {
                "message" if self.is_apart => {
                    Some(alone(format!("{APART}: a message to the page")))
                }
                "message" if self.scope.is_some() => None,
                "message" => (!self.has_posted).then(|| alone(waits("a message of another page"))),
                kind if CLICKS.contains(&kind) => {
                    (!self.has_clicked).then(|| alone(waits("a click of the person")))
                }
                kind if FILLS.contains(&kind) && self.has_filled => None,
                kind => ACTS.contains(&kind).then(|| {
                    of(
                        "the page hears what only a person does, and the solver cannot do it",
                        kind.to_owned(),
                    )
                }),
            }
        });
        let name = (self.is_apart && self.reads_name)
            .then(|| alone(format!("{APART}: the name of the page's window")));
        let events: BTreeSet<(String, String)> = events.chain(name).collect();
        let unreached = self.unreached.difference(&self.reached).map(|on| {
            let what =
                "a click does something at an element that neither a pointer nor the keys come to";
            of(what, on.clone())
        });
        sinks.chain(events).chain(unreached).collect()
    }

    /// How far the visit is at least, in milliseconds since the page began, by its own clock.
    pub fn visit_at(&self) -> f64 {
        self.visit_at
    }

    /// How many answers there are to what the page's code asked so far, and how many of them were a path's to look at: those that the page
    /// gave by itself are not. The same of the kinds of elements that take a click, and of the page that takes a message.
    pub fn arms(&self) -> [[usize; 2]; 2] {
        self.queue.arms()
    }

    /// The work of the last turn, which may have come to its end before it had all that it was given.
    pub fn spent(&self) -> u64 {
        self.spent
    }

    /// The work of its paths in the last turn, which is the same however much of a picture is painted anew.
    pub fn of_paths(&self) -> u64 {
        self.spent - self.painted
    }

    /// What the last turn cost, as units of work: what it did, and what each turn takes beside that.
    pub fn price(&self) -> u64 {
        self.spent + if self.begun.path.is_none() { BESIDE } else { 0 }
    }

    /// It has so many bytes from now on, as with [`Explorer::within`]. Where that is less than it takes, what waits goes until it is enough, those
    /// first that would wait longest.
    pub fn limit(&mut self, most: usize) {
        self.most = most / SHARE * (SHARE - 1);
        self.is_short = !self.has_memory() && !self.make_room();
    }

    /// Whether there is memory for the next step. The worlds may take what all else leaves of it.
    pub(crate) fn has_memory(&self) -> bool {
        let beside = renderer_heap::taken().saturating_sub(self.heap.taken());
        self.heap.limit(self.most.saturating_sub(beside));
        beside < self.most && self.heap.has_room()
    }

    /// Whether the paths that wait take all that there is, though none has more left than what makes it again. A program that counts what it
    /// takes, as [`Counting`] does, comes to its end here and not where the system refuses it the next byte.
    ///
    /// Residual: what makes a path again, the answers and the replies that it had, has no place but memory. The diff that gives the zone's store
    /// those of the paths that stand last has the page go on; until then it ends with `Waits::Full` while paths wait.
    ///
    /// [`Counting`]: renderer_heap::Counting
    fn is_full(&mut self) -> bool {
        // The person's visit is one path, which nobody ends.
        let is_over = |of: &Self| renderer_heap::taken().saturating_sub(of.heap.spare()) > of.most;
        if self.person.is_some() || !self.is_short && !is_over(self) {
            return false;
        }
        // What a step needs beside that is won back as it runs, when its own world is none of those that wait.
        self.make_room();
        self.is_short = is_over(self);
        self.is_short
    }

    /// Takes the next in turn on by as much work. What still waits.
    pub fn turn(&mut self, quantum: u32) -> Waits {
        (self.spent, self.painted) = (0, 0);
        if self.is_full() {
            return Waits::Full;
        }
        if self.reads_ahead() {
            return Waits::New;
        }
        if self.begun.is_outside {
            self.ahead_first = u64::from(READS);
            return match self.ahead.is_empty() {
                true => Waits::Answers,
                false => Waits::New,
            };
        }
        let next = match self.begun.path.take() {
            Some(path) => Some(Turn::Of(Item::World(path))),
            None => {
                self.begun.left = quantum;
                self.chooses()
            }
        };
        let mut work = Work::new(self.begun.left);
        match next {
            None | Some(Turn::Visitor) => {}
            Some(Turn::Of(Item::Side(_) | Item::Gone(_) | Item::Rounds(_) | Item::None)) => {
                unreachable!("it was opened")
            }
            Some(Turn::Of(Item::World(waiting)))
                if waiting.stand.way.is_replaced(self.marked)
                    || self.is_done(waiting.aim.as_ref()) => {}
            Some(Turn::Of(Item::Seek(seek)))
                if seek.of.is_replaced(self.marked) || self.is_done(Some(&seek.aim)) => {}
            Some(Turn::Of(Item::World(waiting))) => self.run(waiting, &mut work),
            Some(Turn::Of(Item::Seek(seek))) => {
                let is_program = seek.aim.attack.is_some();
                self.search(seek, &mut work);
                self.sought.0 += work.charged();
                self.sought.1 += u64::from(is_program) * work.charged();
            }
            Some(Turn::Of(Item::Attack(attack))) => self.seek_attack(*attack),
            Some(Turn::Call) => {
                if let Some(path) = self.calls_next() {
                    self.run(path, &mut work);
                }
            }
        }
        self.spent = work.charged() + std::mem::take(&mut self.copied);
        self.ahead_first = self.spent.max(u64::from(READS));
        self.checks_walks();
        self.longest = self.longest.max(std::mem::take(&mut self.looked));
        self.listens.extend(self.pages.listens());
        if self.begun.path.is_some() {
            return Waits::New;
        }
        let spent = std::mem::take(&mut self.begun).spent + self.spent;
        let asked = std::mem::take(&mut self.asked_new);
        self.counts.heard[0] += u64::from(std::mem::take(&mut self.is_hearing)) * spent;
        if std::mem::take(&mut self.is_way_back) {
            // It is nobody's turn: the one that comes back has that behind it.
            self.counts.again += spent;
            self.others = self.others.saturating_sub(1);
        } else if !self.had_visit {
            let kinds = self.queue.charge(spent + BESIDE, asked);
            self.uncalled.readers.stand(&kinds, &self.queue.tally);
        } else if let Some(had) = &mut self.idles {
            *had += spent + BESIDE;
        }
        if let Some(waits) = self.person_waits() {
            return waits;
        }
        let has_others = self.visit.is_some() || self.kept.waits() || !self.composing.is_empty();
        if !has_others && self.queue.acts().is_none() && self.walks_late() {
            return Waits::New;
        }
        match (self.queue.acts(), self.again.front()) {
            _ if has_others => Waits::New,
            // The first act of a path is as much a part of the page as its scripts are.
            (Some(..2), _) => Waits::New,
            (Some(acts), _) => Waits::Acts(acts - 1),
            _ if self.awaits() || !self.outside.is_empty() => {
                self.goes_on_at().map_or(Waits::Answers, Waits::Time)
            }
            (None, Some(seek)) => Waits::Again(seek.aim.led),
            (None, None) => {
                debug_assert!(
                    !self.misses(),
                    "a page that is over was looked through for the functions that nobody called"
                );
                Waits::Nothing
            }
        }
    }

    /// Who has the next turn.
    fn chooses(&mut self) -> Option<Turn> {
        let is_due = match self.idles {
            _ if !self.has_stood => self.visits < BEFORE_IT_STANDS,
            // The longer it brought nothing new, by the work that it did until then, the more turns the others have for one of it.
            None => {
                let done = self.visit.as_ref().map_or(0, |of| of.stand.way.work);
                self.others > (done - self.brought.min(done)) / self.brought.max(1)
            }
            // One whose page waits for its own clock alone has the share of a lane.
            Some(had) => had <= self.queue.now(),
        };
        let composing = self.next_composing();
        self.queue.has_visitor(self.kept.waits());
        self.had_visit =
            composing.is_none() && self.visit.is_some() && (is_due || self.queue.is_empty());
        (self.visits, self.others) = match self.had_visit {
            true => (self.visits + 1, 0),
            false => (0, self.others + 1),
        };
        let next = match composing {
            Some(path) => Some(Turn::Of(Item::World(path))),
            None if self.had_visit => self.visit.take().map(Item::World).map(Turn::Of),
            None => self.queue.take(),
        };
        let next = next.or_else(|| {
            let again = self.again.pop_front();
            again.map(Item::Seek).map(Turn::Of)
        });
        let next = match next {
            Some(Turn::Visitor) => self.kept.take().map(Item::World).map(Turn::Of),
            next => next,
        };
        let next = match next {
            Some(Turn::Of(Item::Gone(gone))) if gone.start.is_replaced() => None,
            Some(Turn::Of(Item::Gone(gone))) => Some(Turn::Of(Item::World(gone.stands().into()))),
            next => next,
        };
        match next {
            Some(Turn::Of(Item::Side(side))) if side.from.is_replaced(self.marked) => None,
            Some(Turn::Of(Item::Side(side))) => self.opens(*side).map(Turn::Of),
            next => next,
        }
    }

    /// What is done at each question of a path walks none of its trails, or the path does the square of its length. Walks of a whole
    /// path are for where one begins, ends or is told of, and each unit of work pays for some steps of these.
    ///
    /// The same for the records of a world that are looked at for functions behind each call.
    fn checks_walks(&mut self) {
        self.worked += self.spent;
        self.walked += trail::walked();
        debug_assert!(
            self.walked <= FREE_STEPS + STEPS * self.worked,
            "paths were walked {} steps in {} units of work: something goes through all of a path at each question",
            self.walked,
            self.worked
        );
    }

    /// How many units of work there were, and how many steps along paths and through worlds beside, in a build with asserts.
    pub fn steps(&self) -> (u64, u64) {
        (self.worked, self.walked)
    }

    /// What each lane of the queue did, the one with the most work first: its kind with the acts and the repeats of its paths, the units of its work,
    /// the requests that no path had made, and its turns.
    pub fn lanes(&self) -> Vec<String> {
        let mut all: Vec<_> = self.queue.did().collect();
        all.retain(|(_, did)| did[0] > 0);
        all.sort_by_key(|(_, did)| std::cmp::Reverse(did[0]));
        let mut says = Vec::new();
        for ((acts, kind, repeats), [work, asked, turns]) in all {
            says.push(format!(
                "{kind:?} {acts}.{repeats}: {work} units, {asked} requests, {turns} turns"
            ));
        }
        says
    }

    fn is_done(&self, aim: Option<&Aim>) -> bool {
        let Some(aim) = aim else {
            return false;
        };
        aim.attack.as_ref().is_some_and(|of| self.is_moot(of))
            || aim.asks.is_some_and(|of| self.attacks_on.is_moot(&of))
    }

    /// Puts a search where it waits.
    fn wait(&mut self, mut seek: Box<Seek>) {
        if seek.aim.led < 2 {
            self.queue.put(Item::Seek(seek));
        } else {
            self.give_arm(&mut seek.aim);
            self.again.push_back(seek);
        }
    }

    fn search(&mut self, mut seek: Box<Seek>, work: &mut Work) {
        if seek.plan.is_at_end() {
            return self.lead(*seek);
        }
        let Seek {
            search,
            plan,
            held,
            arm,
            aim,
            ..
        } = &mut *seek;
        let search = search.get_or_insert_with(|| self::search(plan, held, arm, aim, work));
        match search.step(work) {
            // The arm does not wait for its text: it goes on without an example, and once more if one is found.
            Answer::More => {
                self.give_arm(&mut seek.aim);
                return self.wait(seek);
            }
            Answer::Text(text) => {
                seek.held = seek.plan.found(&seek.held, &text);
                seek.search = None;
                if !seek.plan.is_at_end() {
                    return self.wait(seek);
                }
                let (source, held) = (seek.plan.source, &seek.held);
                let is_same = |of: &Source| of.held == *held;
                // The source may have its part already, and then the others are sought.
                let has_it = seek.plan.is_half() && seek.of.source(source).is_some_and(is_same);
                let may_be = !seek.plan.has_stand_in() || self.holds(source, held);
                if !has_it && may_be && !seek.aim.has_tried(source, held) {
                    return self.lead(*seek);
                }
            }
            // Where a path took something for the example's sake, what it was asked is not all that led it there.
            Answer::None
                if seek.plan.proves && seek.of.assumed == 0 && seek.aim.fills.is_none() =>
            {
                if let Some(attack) = seek.aim.attack.take() {
                    let next = attack.next(true);
                    self.queue.put(Item::Attack(next.into()));
                    return;
                }
                if cfg!(debug_assertions) {
                    self.refute(&seek);
                }
                self.counts.proven += 1;
                return;
            }
            Answer::None | Answer::Unproven => {}
        }
        let next = seek.otherwise.sources.last();
        let next = next.or(seek.otherwise.halves.last());
        let next = next.and_then(|of| seek.arm.source(*of));
        work.charge(next.map_or(0, |of| of.facts.len().into()));
        match self.next_plan(&mut seek.otherwise, &seek.arm) {
            // Behind a text that led astray there may be none, and another beside it.
            None if !seek.aim.led.is_multiple_of(2) && seek.aim.first.is_some() => {
                let first = seek.aim.first.take().expect("just seen");
                self.seek(&first.path, &first.arm, Some(&first.last), seek.aim);
            }
            None => self.give(&mut seek.aim),
            Some(plan) => {
                let source = seek.of.source(plan.source);
                seek.held = source.expect("a plan is for a source").held.clone();
                seek.search = None;
                seek.plan = plan;
                self.wait(seek);
            }
        }
    }

    /// Gives up what the aim is: the arm runs with its answer given, and of an attack the next text is tried.
    fn give(&mut self, aim: &mut Aim) {
        if let Some(item) = self.given(aim) {
            self.queue.put(item);
        }
    }

    /// What goes on in its place.
    fn given(&mut self, aim: &mut Aim) -> Option<Item> {
        if let Some(attack) = aim.attack.take() {
            // The longer one stays as it was told.
            if attack.shorter.is_some() {
                return None;
            }
            return Some(Item::Attack(attack.next(false).into()));
        }
        let arm = aim.arm.take()?;
        self.counts.given += 1;
        Some(Item::World(arm))
    }

    /// Lets the arm run with its answer given, while its text is still sought or for good.
    fn give_arm(&mut self, aim: &mut Aim) {
        if let Some(arm) = aim.arm.take() {
            self.counts.given += 1;
            self.queue.put(Item::World(arm));
        }
    }

    /// Puts one where it waits.
    pub(crate) fn puts(&mut self, item: Option<Item>) {
        match item {
            Some(Item::Seek(seek)) => self.wait(seek),
            Some(item) => self.queue.put(item),
            None => {}
        }
    }

    /// Seeks what makes the path's sources hold this, for a text that another has in it.
    pub(crate) fn puts_in(
        &mut self,
        put: Option<Put>,
        of: Rc<Way>,
        arm: Rc<Way>,
        mut aim: Aim,
    ) -> Option<Item> {
        let at_once = match &put {
            Some(Put::Made(fact)) => Plan::in_place(fact, &of.sources),
            _ => None,
        };
        let at_once = at_once.filter(|(source, text)| {
            let is_new = !aim.has_tried(*source, text);
            is_new && self.holds(*source, text)
        });
        let put = at_once
            .map(|(source, text)| Put::Source(source, text))
            .or(put);
        let Some((plan, plans, held)) = put.and_then(|put| put.plan(&of)) else {
            return self.given(&mut aim);
        };
        let otherwise = Otherwise {
            plans,
            ..Otherwise::default()
        };
        Some(Item::Seek(Box::new(Seek {
            search: None,
            plan,
            held,
            otherwise,
            of,
            arm,
            aim,
        })))
    }

    /// Goes back to where the source was read and on with the text that was found. That of a value in JSON goes into the JSON first.
    fn lead(&mut self, seek: Seek) {
        let Seek {
            plan,
            held,
            of,
            arm,
            mut aim,
            ..
        } = seek;
        let source = plan.source;
        if aim.has_tried(source, &held) {
            return self.give(&mut aim);
        }
        aim.tried.push((source, held.clone()));
        if plan.is_half() {
            aim.half = Some(source);
        }
        if let Some(value) = of.source(source).and_then(|of| of.within.clone()) {
            let units: Vec<u16> = held.units().collect();
            let literal = Text::from_units(&json::quoted(&units));
            let put = within(&of, &value, Some(&literal));
            let item = self.puts_in(put, of, arm, aim);
            return self.puts(item);
        }
        // With the text that the path has it goes where that went, and with those of the visit where the visit goes. A value in JSON
        // comes to either that is spelled so already.
        let known = of.source(source).expect("a plan is for a source");
        let is_visits = known.visit == held && of.finds_visits_beside(known);
        if known.held == held || is_visits && !of.has_acts() {
            return self.give(&mut aim);
        }
        aim.led += 1;
        let mut stand = self.back(&of, source, held);
        stand.way.is_led = true;
        stand.way.leap = arm.leap.filter(|_| aim.is_far).map(Leap::with_text);
        if let Some(from) = aim.fills {
            self.queue.put(Item::World(Box::new(Waiting {
                stand,
                from,
                others: Trail::default(),
                aim: None,
                rank: aim.rank,
            })));
            return;
        }
        let from = aim.question.saturating_add(1);
        let others = of.asked();
        self.queue.put(Item::World(Box::new(Waiting {
            stand,
            from,
            others,
            rank: aim.rank.clone(),
            aim: Some(aim),
        })));
    }

    /// Another world that stands where this one does, if one does.
    pub(crate) fn other_of(&mut self, stands: &mut Option<Root>) -> Option<Root> {
        let other = stands.as_ref()?.beside();
        other.or_else(|| {
            self.enter(stands.take().expect("just seen"));
            let other = self.world.fork();
            *stands = Some(self.leave());
            Some(other)
        })
    }

    /// Another path that goes on from where this one stands.
    pub(crate) fn beside(&mut self, stand: &mut Stand) -> Stand {
        Stand {
            root: self.other_of(&mut stand.root),
            tells: stand.tells,
            way: stand.way.clone(),
            replay: stand.replay.clone(),
            owed: stand.owed,
        }
    }

    /// The path `of` as it stands at its read of the source, where it finds this text.
    pub(crate) fn back(&mut self, of: &Way, source: Name, held: Text) -> Stand {
        let read = of.source(source).expect("a plan is for a source");
        let read = read.read.clone();
        let Some(other) = self.other_of(&mut read.root.borrow_mut()) else {
            return Stand::behind(&read.way, of, source, held);
        };
        self.enter(other);
        self.find(held.clone());
        let root = self.leave();
        let mut way = read.way.clone();
        // The sources it read later hold what the path found there, not what they held on the visit.
        way.later = Later::behind(&way, of, source, held.clone());
        way.due = of.all_acts(way.acts.len());
        let known = of.source(source).expect("a plan is for a source");
        if held != known.visit && self.is_beside(source) {
            way.force();
        }
        way.reads(Source {
            held,
            facts: self.texts(source),
            is_sought: false,
            asked: RefCell::default(),
            digest: 0,
            read,
            ..known.clone()
        });
        Stand::at(root, way)
    }

    /// In a debug build, asks the page itself about a proof: no text of up to three of the letters that the facts name leads to
    /// the arm. A text that does says that one of them holds for every text only by its word.
    fn refute(&mut self, seek: &Seek) {
        let letters = seek.plan.letters(&seek.arm.sources);
        let mut texts: Vec<Vec<u16>> = vec![Vec::new()];
        let mut at = 0;
        while at < texts.len() {
            let text = texts[at].clone();
            at += 1;
            if text.len() < 3 {
                texts.extend(
                    letters
                        .iter()
                        .map(|letter| [&text[..], &[*letter]].concat()),
                );
            }
            let held = Text::from_units(&text);
            let comes = self.holds(seek.plan.source, &held) && self.comes(seek, held.clone());
            let facts = seek.arm.source(seek.plan.source).map(|of| &of.facts);
            assert!(
                !comes,
                "{:?} leads to an arm that was proven to have no text. What was taken to hold for every text: {facts:?}",
                held.to_string()
            );
        }
    }

    /// Whether the path comes to the aim's question with the aim's answers where the source holds this text, as far as a little
    /// work shows it.
    fn comes(&mut self, seek: &Seek, held: Text) -> bool {
        let printed = std::mem::take(&mut self.pages.interpreter.printed);
        // What the page does here is nobody's visit.
        self.pages.notes = false;
        self.pages.interpreter.skew = 0.0;
        let stand = self.back(&seek.of, seek.plan.source, held);
        let mut here = self.stand(stand, u32::MAX, Trail::default(), None);
        let mut work = Work::new(1 << 16);
        let comes = loop {
            self.rests_where_due(&here);
            let rest = self.pages.run(&mut self.world, &mut work);
            here.way.acting = here.way.acting.behind(&rest);
            match rest {
                Rest::Full | Rest::Script(Script::Full) => {
                    self.world.collect();
                    if !self.heap.has_room() {
                        break false;
                    }
                }
                Rest::Script(Script::Missing(code)) => {
                    match self.takes_place(&mut here, code) {
                        Some(true) => {
                            self.rests_where_due(&here);
                            continue;
                        }
                        Some(false) => break false,
                        None => {}
                    }
                    if renderer_js::make(self.store, code, u32::MAX >> 1).is_err() {
                        break false;
                    }
                }
                Rest::Script(Script::Pattern(id)) => {
                    renderer_js::pattern::make(self.store, id, u32::MAX >> 1);
                }
                Rest::Script(Script::Read { text, entry, .. }) => {
                    let quantum = u32::MAX >> 1;
                    let world = &mut self.world;
                    if renderer_js::read(self.store, world, text, entry, quantum).is_err() {
                        break false;
                    }
                }
                Rest::Script(Script::Source {
                    source,
                    example,
                    patterns,
                }) => {
                    self.read(&mut here, source, example, patterns);
                }
                Rest::Script(Script::Fork { likely, .. })
                    if here.way.questions() == seek.aim.question =>
                {
                    break here.way.answered(&seek.aim.before) && likely == Some(seek.aim.answer);
                }
                Rest::Script(Script::Fork { likely, .. }) => {
                    let told = here.replay.as_ref();
                    let told = told.and_then(|replay| replay.next(&here.way));
                    let told = told.map(|asked| asked.answer);
                    let Some(answer) = told.or(likely) else {
                        break false;
                    };
                    self.is_asked(&mut here);
                    here.way = here.way.with(answer, likely, None);
                    self.tells(answer);
                }
                Rest::Write { .. }
                | Rest::Goes { .. }
                | Rest::Leaves(_)
                | Rest::Fired(_)
                | Rest::Acts(_)
                | Rest::Missed(_) => {}
                Rest::Gave => self.gave(&mut here),
                Rest::Whose(value) => self.says_whose(&here, value),
                Rest::Ask(asked) => {
                    if !self.asked(&mut here, asked, false) {
                        break false;
                    }
                }
                Rest::Waits { time, .. } => {
                    let is_lost = match self.acts(&mut here, false) {
                        Next::Done => false,
                        Next::Lost => true,
                        Next::Nothing => {
                            here.way.stood += 1;
                            // A path with a call ends where that is over, as it does where it goes on by itself.
                            let has_more = self.is_behind_call(&mut here);
                            let time = time.filter(|_| has_more.is_none());
                            has_more == Some(false)
                                || matches!(self.waits(&mut here, time), Then::Rests(..))
                        }
                    };
                    if is_lost {
                        break false;
                    }
                }
                Rest::Between => {
                    if self.acts(&mut here, false) == Next::Lost {
                        break false;
                    }
                }
                Rest::Turn(until) => {
                    if Pages::is_idle(&self.world) {
                        match self.acts(&mut here, false) {
                            Next::Done => continue,
                            Next::Lost => break false,
                            Next::Nothing => here.way.stood += 1,
                        }
                    }
                    self.hears_until(&mut here, until);
                }
                Rest::Done if self.acts(&mut here, true) == Next::Done => {}
                _ => break false,
            }
        };
        drop(self.leave());
        self.pages.interpreter.printed = printed;
        // The page of no path threw it, and made these.
        drop(self.pages.threw());
        self.pages.interpreter.made.get_mut().clear();
        comes
    }

    /// The page before anything of it ran.
    pub(crate) fn first_world(&mut self) -> Root {
        let first = self.first.take().expect("the first world is never let go");
        let empty = self.world.switch(first);
        let root = self.world.fork();
        self.first = Some(self.world.switch(empty));
        root
    }

    /// Has a path that makes a request again go on from there before all others.
    pub(crate) fn composes(&mut self, stand: Stand) {
        self.composing.push_back(Waiting::at(stand).into());
    }

    /// Goes on where a path stands, from the page's start where its world went.
    fn stand(
        &mut self,
        stand: Stand,
        from: u32,
        others: Trail<Answered>,
        aim: Option<Aim>,
    ) -> Here {
        let (root, way) = match stand.root {
            Some(root) => (root, stand.way),
            None => {
                let last = (stand.replay.as_ref()).and_then(|replay| replay.station.as_ref());
                last.and_then(|last| self.at_station(&stand.way, last))
                    .unwrap_or_else(|| (self.first_world(), stand.way))
            }
        };
        self.enter(root);
        if let Some(answer) = stand.tells {
            self.tells(answer);
        }
        Here {
            way,
            replay: stand.replay,
            owed: stand.owed,
            from,
            others,
            aim,
            rank: Rank::default(),
            brings: self.begun.brings,
            ticks: self.begun.ticks,
            before: self.begun.spent,
            looked: 0,
        }
    }

    pub(crate) fn enter(&mut self, root: Root) {
        self.empty = Some(self.world.switch(root));
    }

    pub(crate) fn leave(&mut self) -> Root {
        let empty = self.empty.take().expect("a world is left that was entered");
        self.world.switch(empty)
    }

    /// Puts the path where it waits after this work. One whose world had gone stays before all others until it has done as much
    /// as the way back took.
    fn rest(&mut self, root: Root, here: Here, work: &Work) {
        let waiting = Self::rested(root, here, work);
        self.queues(waiting);
    }

    fn queues(&mut self, waiting: Box<Waiting>) {
        if waiting.stand.way.composing.of.is_some() {
            return self.composes_on(waiting);
        }
        match waiting.stand.owed > 0 {
            true => self.queue.put_first(Item::World(waiting)),
            false => self.goes_on(waiting),
        }
    }

    /// Whether the order of the paths says when it has a turn. The person's visit is alone, and what it is asked to do again goes before all.
    fn is_ranked(&self, here: &Here) -> bool {
        self.person.is_none() && here.way.composing.of.is_none()
    }

    /// The turn goes on where the path stands, with what is `left` of it.
    fn goes_on_in(
        &mut self,
        mut here: Here,
        asked: HashSet<Vec<(u32, u32)>>,
        (left, is_outside): (u32, bool),
        work: &Work,
    ) {
        here.way.printed = std::mem::take(&mut self.pages.interpreter.printed);
        self.assumes(&mut here);
        let root = self.leave();
        self.begun = Begun {
            left,
            is_on: true,
            is_outside,
            spent: here.before + work.charged(),
            brings: here.brings,
            ticks: here.ticks,
            asked,
            reading: None,
            path: Some(Self::parted(root, here, work)),
        };
    }

    /// The turn is over.
    fn rested(root: Root, mut here: Here, work: &Work) -> Box<Waiting> {
        if here.is_made_again() {
            // Its place is that of the turn which it comes back for.
            return Self::parted(root, here, work);
        }
        let (way, rank) = (&here.way, &mut here.rank);
        rank.had_turn(here.brings, here.ticks);
        // Half a script brings nothing, as half an act does.
        rank.goes_on = way.acting != Acting::Over || rank.loads;
        // One that is led to an arm is there for that until it came.
        if here.aim.is_none() {
            rank.asked = way.questions();
        }
        if let Some(visitor) = &mut rank.visitors {
            visitor.goes_on(here.before + work.charged() + BESIDE, here.brings);
        }
        Self::parted(root, here, work)
    }

    /// The path as it stands behind this work.
    fn parted(root: Root, here: Here, work: &Work) -> Box<Waiting> {
        let Here {
            mut way,
            replay,
            owed,
            from,
            others,
            aim,
            rank,
            ..
        } = here;
        let done = work.charged();
        let replay = match replay {
            Some(replay) if replay.is_there(&way) => {
                replay.is_over(&mut way);
                None
            }
            replay => replay,
        };
        let owed = match replay {
            Some(_) => owed + done,
            None => owed.saturating_sub(done),
        };
        let stand = Stand {
            replay,
            owed,
            ..Stand::at(root, way)
        };
        Box::new(Waiting {
            stand,
            from,
            others,
            aim,
            rank,
        })
    }

    /// Puts a path where it waits for its next turn.
    pub(crate) fn goes_on(&mut self, waiting: Box<Waiting>) {
        let Stand { way, replay, .. } = &waiting.stand;
        if is_visits(way) && !way.is_led && replay.is_none() {
            let other = self.visit.replace(waiting);
            debug_assert!(other.is_none(), "two paths go where the visit does");
        } else if waiting.rank.visitors.is_some() && !waiting.rank.only_ticks() {
            self.kept.put(waiting);
        } else {
            self.queue.put(Item::World(waiting));
        }
    }

    /// Whether the path that runs may go on after its world was traced. Where memory is short what waits lets its worlds go.
    fn has_room(&mut self, here: &Here) -> bool {
        if self.has_memory() || self.make_room() {
            return true;
        }
        here.way.let_go();
        self.world.collect_all();
        self.heap.trim();
        self.has_memory()
    }

    fn run(&mut self, waiting: Box<Waiting>, work: &mut Work) {
        let Waiting {
            stand,
            from,
            others,
            aim,
            rank,
        } = *waiting;
        let mut here = self.stand(stand, from, others, aim);
        here.rank = rank;
        let mut asked = std::mem::take(&mut self.begun.asked);
        let mut reading = self.begun.reading.take();
        // A world that waits for a text to be read is none to begin at, as the reading is not in it.
        if reading.is_none() {
            self.leaves_station(&mut here);
        }
        self.is_way_back = here.is_made_again();
        self.is_hearing = here.rank.hears;
        self.pages.interpreter.printed = std::mem::take(&mut here.way.printed);
        #[cfg(debug_assertions)]
        if self.forgets && !self.begun.is_on {
            self.pages.lets_go(&mut self.world);
        }
        let mut gap = None;
        let mut counted = 0;
        // The first turn of a call of a function is as long as any: it is there for what the function asks for.
        let is_call = here.way.called().is_some() && here.way.acts.is_empty();
        let thrown = loop {
            if here.way.is_led && is_visits(&here.way) && !here.is_made_again() {
                return self.loses(here);
            }
            let is_visit = here.is_visits();
            if is_visit && !self.has_stood {
                self.visit_is = VisitIs::Goes;
            }
            // What the page has to say to who shows it is work, so a path that is made again has it where it was the visit's, and nobody hears it.
            let is_as_visits = is_visit || here.is_made_again() && here.way.is_visits_so_far();
            self.pages.notes = is_as_visits;
            self.pages.has_person = is_visit && self.person.is_some();
            self.pages.has_tabs = self.person.is_none();
            self.pages.frame = is_visit && self.pictures.is_some();
            if is_visit {
                self.asks_frames();
            }
            self.rests_between(&here);
            if here.way.composing.is_over {
                break 0;
            }
            let start = self.pages.interpreter.start;
            self.pages.interpreter.skew = here.way.composing.of.as_ref().map_or(0.0, |of| of.skew);
            self.pages.now = self.person.is_some().then_some(start + self.gone);
            self.pages.heeds = self.person.is_some() && self.hears_outside(&mut here);
            // The page goes on behind its picture, whose work is none of its own.
            let before = work.charged();
            let painted = match is_visit {
                true => self.paints(work),
                false => Poll::Ready(()),
            };
            let of_picture = work.charged() - before;
            counted += of_picture;
            self.painted += of_picture;
            if painted.is_ready()
                && let Some(mut text) = reading.take()
            {
                let piece = &mut Work::new(READS);
                match text.goes_on(self.store, &mut self.world, piece) {
                    Poll::Pending => {
                        let left = u32::try_from(work.left()).unwrap_or(0).max(1);
                        self.goes_on_in(here, asked, (left, false), work);
                        self.begun.reading = Some(text);
                        return;
                    }
                    Poll::Ready(Ok(())) => {}
                    Poll::Ready(Err(what)) => {
                        gap = Some(what);
                        break Pages::thrown(&self.world);
                    }
                }
            }
            let rest = match painted {
                Poll::Pending => Rest::Quantum,
                Poll::Ready(()) => self.pages.run(&mut self.world, work),
            };
            self.has_made(&mut here);
            let threw = self.pages.threw().into_iter();
            self.threw.extend(threw.map(|what| (what, is_visit)));
            if is_visit {
                self.happened(&here);
            } else if is_as_visits {
                drop(self.pages.happened(&mut self.world));
            }
            here.way.work += work.charged() - counted;
            counted = work.charged();
            here.way.acting = here.way.acting.behind(&rest);
            here.rank.loads &= !matches!(rest, Rest::Waits { requests: 0, .. } | Rest::Done);
            if is_visit && here.brings {
                self.brought = here.way.work;
                self.idles = None;
            }
            match rest {
                Rest::Full | Rest::Script(Script::Full) => {
                    self.world.collect();
                    if !self.has_room(&here) {
                        gap = Some(NO_ROOM);
                        break Pages::thrown(&self.world);
                    }
                }
                // The picture before it is not done yet.
                Rest::Quantum if reading.is_some() => {
                    let left = u32::try_from(work.left()).unwrap_or(0).max(1);
                    self.goes_on_in(here, asked, (left, false), work);
                    self.begun.reading = reading;
                    return;
                }
                Rest::Quantum | Rest::Script(Script::Quantum) => {
                    if let Some(left) = work.rested().filter(|_| self.is_ranked(&here)) {
                        return self.goes_on_in(here, asked, (left, false), work);
                    }
                    if here.way.called().is_none() {
                        // Who is in a function that is not new was in those around it before.
                        let calls = interpret::calls(&self.world.mem, &self.world.stack);
                        let new = calls.take_while(|(code, _)| self.entered.insert(*code));
                        let is_new = new.count() > 0;
                        here.brings |= is_new && here.rank.visitors.is_some();
                    }
                    self.looks_past(&here, false);
                    here.way.printed = std::mem::take(&mut self.pages.interpreter.printed);
                    self.assumes(&mut here);
                    let root = self.leave();
                    return self.rest(root, here, work);
                }
                Rest::Script(Script::Outside) if self.is_ranked(&here) => {
                    // It may have come since it saw what it needs.
                    let is_heard = std::mem::replace(&mut here.way.heard, self.heard) != self.heard;
                    let left = u32::try_from(work.left()).unwrap_or(0).max(1);
                    return self.goes_on_in(here, asked, (left, !is_heard), work);
                }
                Rest::Script(Script::Outside) => {
                    here.way.printed = std::mem::take(&mut self.pages.interpreter.printed);
                    self.assumes(&mut here);
                    let root = self.leave();
                    // It rested since it saw what it needs, which may have come by now: it looks once more before it waits.
                    if std::mem::replace(&mut here.way.heard, self.heard) != self.heard {
                        return self.queues(Self::rested(root, here, work));
                    }
                    return self.outside.push(*Self::rested(root, here, work));
                }
                Rest::Script(Script::Missing(code)) => {
                    match self.takes_place(&mut here, code) {
                        Some(true) => continue,
                        Some(false) => return self.loses(here),
                        None => {}
                    }
                    self.meets(&here, code);
                    here.brings = true;
                    self.called.insert(code);
                    self.is_nobodys(&here.way, code);
                    // Residual: the function is compiled in one go. A compiler that rests is an item of the queue once the
                    // scheduler orders it; until then a function of megabytes holds every world up when it is first called.
                    if let Err(what) = renderer_js::make(self.store, code, u32::MAX >> 1) {
                        gap = Some(what);
                        break Pages::thrown(&self.world);
                    }
                }
                Rest::Script(Script::Pattern(id)) => {
                    renderer_js::pattern::make(self.store, id, u32::MAX >> 1);
                }
                Rest::Script(Script::Read { text, entry, given }) => {
                    self.compiles(&here, &entry, &text, given);
                    reading = Some(Reading::of(text, entry));
                }
                Rest::Script(Script::Gap(what)) => {
                    gap = Some(what);
                    break Pages::thrown(&self.world);
                }
                Rest::Script(Script::Fork {
                    question, likely, ..
                }) => {
                    match self.fork(&mut here, question, likely) {
                        Forked::Stops => break 0,
                        Forked::Repeats => {
                            drop(self.leave());
                            return;
                        }
                        Forked::Anew => return,
                        Forked::Drifts => return self.loses(here),
                        Forked::Settled => {}
                        // The next round of a loop. What it asked in this turn already it asks behind the arms that it left there: a loop
                        // over what nobody knows leaves one with each round, and would take the memory that all others need.
                        Forked::Parted if !asked.insert(self.calls()) && !is_call => {
                            here.way.printed = std::mem::take(&mut self.pages.interpreter.printed);
                            let root = self.leave();
                            return self.rest(root, here, work);
                        }
                        Forked::Parted => {}
                    }
                }
                Rest::Script(Script::Source {
                    source,
                    example,
                    patterns,
                }) => {
                    self.read(&mut here, source, example, patterns);
                }
                Rest::Write { by, parser, text } => self.write(&here, by, parser, text),
                Rest::Goes { member, text } => self.goes(&here, member, text),
                Rest::Fired(value) => {
                    if self.fired(&here, value) {
                        self.assumes(&mut here);
                        drop(self.leave());
                        return;
                    }
                }
                Rest::Ask(asked) => {
                    self.asked(&mut here, asked, true);
                }
                Rest::Leaves(leaves) => self.leaves(&mut here, leaves, is_visit),
                Rest::Waits { time, .. } => {
                    if is_visit {
                        self.visit_at = self.since();
                        if self.asks_frames() {
                            continue;
                        }
                    }
                    if self.person.is_some() {
                        match self.goes_on_alone(&mut here, time) {
                            true => continue,
                            false => return self.sleeps(here),
                        }
                    }
                    // What was done here was done before anything came.
                    match self.acts(&mut here, false) {
                        Next::Done => continue,
                        Next::Lost => return self.loses(here),
                        Next::Nothing => {}
                    }
                    if self.takes_up(&mut here) {
                        continue;
                    }
                    let time = match self.is_behind_call(&mut here) {
                        // What the page would go on with is what it does on the path where nobody called.
                        Some(false) => {
                            self.finds_uncalled(&mut here, Stands::Over);
                            break Pages::thrown(&self.world);
                        }
                        Some(true) => None,
                        None => time,
                    };
                    match self.waits(&mut here, time) {
                        Then::Gives => here.ticks |= self.had_the_same(&here.way),
                        Then::Goes => {
                            let time = time.expect("it waits for its clock");
                            if is_visit {
                                self.idles.get_or_insert(self.queue.now());
                            }
                            here.ticks = true;
                            self.invites(&mut here, Stands::Passes(time));
                        }
                        // One that rests for good stands as one that has nothing left.
                        Then::Rests(entry, _) if self.is_unsent(entry) => {
                            match self.acts(&mut here, true) {
                                Next::Done => continue,
                                Next::Lost => return self.loses(here),
                                Next::Nothing => return self.pause(here, entry, None),
                            }
                        }
                        Then::Rests(entry, until) => return self.pause(here, entry, until),
                        Then::Drifts => return self.loses(here),
                    }
                    here.way.stood += 1;
                }
                Rest::Frame => self.visit_shows(),
                Rest::Turn(until) => {
                    let is_idle = Pages::is_idle(&self.world);
                    if self.person.is_some() {
                        if is_idle {
                            self.goes_on_alone(&mut here, None);
                        }
                        continue;
                    }
                    if is_idle {
                        match self.acts(&mut here, false) {
                            Next::Done => continue,
                            Next::Lost => return self.loses(here),
                            Next::Nothing => {}
                        }
                        self.invites(&mut here, Stands::Between);
                        here.way.stood += 1;
                    }
                    self.hears_until(&mut here, until);
                }
                Rest::Between => match self.acts(&mut here, false) {
                    Next::Done => {}
                    Next::Lost => return self.loses(here),
                    Next::Nothing => {
                        here.looked = self.pages.begun(&self.world) + 1;
                        self.invites(&mut here, Stands::Between);
                    }
                },
                Rest::Missed(what) => here.way.missed = Some(what),
                Rest::Gave => self.gave(&mut here),
                Rest::Whose(value) => self.says_whose(&here, value),
                Rest::Acts(by) => {
                    if !self.acts_by(&mut here, by) {
                        return self.loses(here);
                    }
                }
                Rest::Done => {
                    if is_visit && self.asks_frames() {
                        continue;
                    }
                    if self.person.is_some() {
                        match self.goes_on_alone(&mut here, None) {
                            true => continue,
                            false => return self.sleeps(here),
                        }
                    }
                    match self.acts(&mut here, false) {
                        Next::Done => continue,
                        Next::Lost => return self.loses(here),
                        Next::Nothing if self.hears_told(&mut here) => continue,
                        Next::Nothing => {}
                    }
                    match self.acts(&mut here, true) {
                        Next::Done => {}
                        Next::Lost => return self.loses(here),
                        Next::Nothing if self.takes_up(&mut here) => {}
                        Next::Nothing if self.hears_later(&here) => {
                            return self.pause(here, TOLD_AT, None);
                        }
                        Next::Nothing => {
                            self.invites(&mut here, Stands::Over);
                            break Pages::thrown(&self.world);
                        }
                    }
                }
                rest => unreachable!("a page whose document was given whole rests for {rest:?}"),
            }
        };
        if here.way.composing.of.is_some() {
            drop(self.leave());
            return self.never_comes(&here, None);
        }
        self.looks_past(&here, true);
        self.assumes(&mut here);
        drop(self.leave());
        here.way.printed = std::mem::take(&mut self.pages.interpreter.printed);
        here.way.missed = gap.or(here.way.missed);
        self.end(&here, thrown, false);
        self.ends(&mut here);
    }

    /// The path does not come to what it is there for: it is none.
    fn loses(&mut self, here: Here) {
        drop(self.leave());
        self.never_comes(&here, None);
        self.miss(here.aim);
    }

    /// The page stands on this path, for somebody to do something.
    pub(crate) fn stands_visit(&mut self, here: &Here) {
        if here.is_visits() && !std::mem::replace(&mut self.has_stood, true) {
            self.visit_is = VisitIs::Stood(self.worked);
        }
    }

    /// The path ended. One whose page asks nothing any more, for the text of its aim says it, was where that should lead.
    fn ends(&mut self, here: &mut Here) {
        let is_there = |aim: &Aim| {
            let is_next = here.way.questions() == aim.question;
            is_next && here.way.answered(&aim.before) && aim.is_answered_without(None)
        };
        if let Some(aim) = here.aim.take_if(|aim| is_there(aim)) {
            self.counts.solved += 1;
            self.marked += u32::from(!aim.mark.replace(true));
        }
        self.miss(here.aim.take());
    }

    /// The path of an aim ended before it was where it should lead.
    fn miss(&mut self, aim: Option<Aim>) {
        if let Some(mut aim) = aim {
            self.counts.strayed += u32::from(aim.attack.is_none());
            self.give(&mut aim);
        }
    }

    /// Lets the path rest until the request at this place is answered, or until that moment: see [`Then::Rests`].
    fn pause(&mut self, mut here: Here, entry: u32, until: Option<f64>) {
        if here.way.composing.of.is_some() {
            drop(self.leave());
            return self.never_comes(&here, Some(entry));
        }
        if here.is_visits() && !self.has_stood {
            self.visit_is = VisitIs::Waits(entry);
        }
        self.looks_past(&here, false);
        here.rank.had_turn(here.brings, here.ticks);
        self.assumes(&mut here);
        let thrown = Pages::thrown(&self.world);
        self.pages.waits_again(&mut self.world);
        here.way.printed = std::mem::take(&mut self.pages.interpreter.printed);
        let is_unsent = self.is_unsent(entry);
        let is_over = is_unsent || entry == TOLD_AT;
        here.rank.hears = false;
        let stands = if is_over {
            Stands::Over
        } else {
            Stands::Between
        };
        self.invites(&mut here, stands);
        if is_over {
            self.end(&here, thrown, is_unsent);
            self.ends(&mut here);
        }
        let stand = Stand {
            replay: here.replay.take(),
            ..Stand::at(self.leave(), here.way)
        };
        let path = Waiting {
            stand,
            from: here.from,
            others: here.others,
            aim: here.aim,
            rank: here.rank,
        };
        self.rest_for(entry, until, path);
    }

    pub(crate) fn end(&mut self, here: &Here, thrown: u32, waits: bool) {
        let way = &here.way;
        let name = |name: &Name| self.store.text(*name).to_string();
        self.ended.push(End {
            printed: way.printed.clone(),
            held: way
                .read()
                .filter(|_| self.tells_held)
                .map(|source| (name(&source.name), source.held.to_string()))
                .collect(),
            given: way.given(),
            thrown,
            gap: way.missed,
            is_visits: here.is_visits(),
            assumed: words(way.assumed).collect(),
            waits,
        });
    }

    /// The path reads a source: the first time it keeps the world as it stands, and later finds what it found then.
    ///
    /// Residual: a source that holds a text is taken never to hold anything else: that an item of the storage which is there might be none is
    /// asked by no path. A proof that no text leads to an arm leaves out `null` until a path may have less than the visit has.
    fn read(&mut self, here: &mut Here, source: Name, example: Value, patterns: Value) {
        if let Some(known) = here.way.source(source) {
            self.find(known.held.clone());
            return;
        }
        if !text::is_text(example) {
            match here.way.later.get(source).cloned() {
                Some(text) => self.finds_item(&mut here.way, source, text),
                None => self.may_have(here, source),
            }
            return;
        }
        let is_made = self.is_made(&mut here.way, source);
        let entered = self.entered(source, example, patterns);
        let mut way = here.way.clone();
        way.printed = self.pages.interpreter.printed.clone();
        let root = RefCell::new(Some(self.world.fork()));
        let read = Rc::new(Read {
            root,
            way: way.into(),
        });
        let visit = match is_made {
            true => Text::from(MADE),
            false => entered
                .clone()
                .unwrap_or_else(|| text::whole(self.store, &self.world.mem, example)),
        };
        let held = here.way.later.get(source).cloned();
        let held = held.or_else(|| (is_made || entered.is_some()).then(|| visit.clone()));
        if let Some(text) = &held {
            self.find(text.clone());
        }
        let held = held.unwrap_or_else(|| visit.clone());
        if held != visit && self.is_beside(source) {
            here.way.force();
        }
        let class = self.class_of(source);
        here.way.reads(Source {
            is_made,
            name: source,
            held,
            visit,
            class,
            facts: self.texts(source),
            is_sought: false,
            asked: RefCell::default(),
            digest: 0,
            read,
            within: None,
        });
    }

    /// Whether the source is the status or a header of a reply. A path that finds another than the visit is forced: what the server said it said with
    /// that.
    fn is_beside(&self, source: Name) -> bool {
        is_beside(&self.store.text(source).to_string())
    }

    fn is_status(&self, source: Name) -> bool {
        self.store.text(source).to_string().starts_with(STATUS)
    }

    /// Whether the source is the text of a reply that nobody sent, or of one to which the page was given another status than it came with, whose
    /// text is made up from there on.
    fn is_made(&self, way: &mut Way, source: Name) -> bool {
        let name = self.store.text(source).to_string();
        let Some((id, to)) = replied_to(&name).filter(|_| !is_beside(&name)) else {
            return is_of_code(&name);
        };
        if way.made.iter().any(|made| made.id == id) {
            return true;
        }
        let status = way.source(self.store.name(&format!("{STATUS}{name}")));
        let is_other = status.is_some_and(|of| {
            let is_of = |wanted: &Wanted| wanted.held.sources().any(|name| name == of.name);
            let mut values = way.values.iter();
            of.held != of.visit || values.any(|wanted| wanted.given && is_of(wanted))
        });
        if is_other {
            let to = to.to_owned();
            way.made = way.made.with(Rc::new(Made { id, to }));
        }
        is_other
    }

    /// Whether the attacker sets the source, who has no hold on the window of a page that is apart.
    pub(crate) fn class_of(&mut self, source: Name) -> Class {
        let name = self.store.text(source).to_string();
        let is_name = name == "window.name";
        self.reads_name |= is_name;
        match self.is_apart && (is_name || name == OPENER) {
            true => Class::Other,
            false => source_of(&name).class,
        }
    }

    /// What the person gives a field: the example of the page, or where it has none one by the field's name, or one that its patterns lead to.
    /// They are what is known of the source from here on. `None` for any other source.
    fn entered(&mut self, source: Name, example: Value, patterns: Value) -> Option<Text> {
        if patterns == Value::HOLE {
            return None;
        }
        let mem = &self.world.mem;
        let cells = *mem.get(Row::at(patterns)).cells;
        let text = |i| Some(text::whole(self.store, mem, cells.get(mem, i)?).to_string());
        let all = (0..)
            .step_by(2)
            .map_while(|i| Some((text(i)?, text(i + 1)?)));
        let all: Vec<Arc<Program>> = all.map(|(of, flags)| self.program(&of, &flags)).collect();
        self.entries.entry(source).or_insert_with(|| all.clone());
        let given = text::whole(self.store, mem, example);
        if !given.is_empty() {
            return Some(given);
        }
        let name = self.store.text(source).to_string();
        let name = name.strip_prefix(TYPED).unwrap_or_default();
        let filler = Text::from(&stands::filler_text(name)[..]);
        if self.holds(source, &filler) {
            return Some(filler);
        }
        // Residual: patterns that ask for more work than this have the field stay empty. The next diff has the search wait as one for an arm
        // does; it shows as a form whose field with a long pattern of its own is sent empty.
        const MOST: u32 = 1 << 20;
        let tests = all.iter().map(|of| (Test::Pattern(of.clone()), true));
        let not_empty = (Test::Pattern(self.program("^[^]", "")), true);
        let mut search = Search::new(Alphabet::any(), tests.chain([not_empty]));
        match search.step(&mut Work::new(MOST)) {
            Answer::Text(found) if self.holds(source, &found) => Some(found),
            _ => Some(given),
        }
    }

    /// The programs of the patterns that all texts of a source match, if not every text is one.
    fn language(&self, source: Name) -> Vec<Arc<Program>> {
        if let Some(all) = self.entries.get(&source) {
            return all.clone();
        }
        let pattern = source_of(&self.store.text(source).to_string()).texts;
        pattern.map(|of| self.program(of, "")).into_iter().collect()
    }

    fn program(&self, pattern: &str, flags: &str) -> Arc<Program> {
        let id = pattern::ready(self.store, pattern, flags);
        let made = self.store.pattern(id).made().map(|made| &made.program);
        let Some(Ok(program)) = made else {
            panic!("the pattern of a source is one: {pattern}");
        };
        program.clone()
    }

    /// Whether a source can hold the text.
    fn holds(&self, source: Name, text: &Text) -> bool {
        self.language(source).iter().all(|program| {
            let mut search = Match::new(0);
            search.step(program, text, &mut Work::new(1 << 20)) == Outcome::Found
        })
    }

    /// What is known of a source before any question: which texts it can hold.
    pub(crate) fn texts(&self, source: Name) -> Trail<Rc<Fact>> {
        let all = self.language(source).into_iter();
        all.fold(Trail::default(), |all, program| {
            all.with(Self::is_of(source, program))
        })
    }

    /// The source holds one of the texts that a pattern matches.
    fn is_of(source: Name, program: Arc<Program>) -> Rc<Fact> {
        Rc::new(Fact {
            test: Test::Pattern(program),
            yes: true,
            given: false,
            holds: Holds::ForEvery,
            steps: [Step::Of(source)].into(),
            number: None,
            pattern: None,
            held: Vec::new(),
        })
    }

    /// The plan, behind the same for each wish that somebody has for its source.
    fn wished(&self, plan: Plan) -> Vec<Plan> {
        let wishes = wishes(&self.store.text(plan.source).to_string(), &self.address);
        let with = |wish: &String| plan.wishing(Self::is_of(plan.source, self.program(wish, "")));
        let mut all: Vec<Plan> = wishes.iter().map(with).collect();
        all.push(plan);
        all
    }

    /// The read that rests finds this text.
    pub(crate) fn find(&mut self, text: Text) {
        let text = Value::name(self.store.intern(text).0);
        machine::give(&mut self.world.stack, text);
    }

    /// What the paths so far did with an unknown as if it were the text at hand, in words. Where that is anything, the analysis is
    /// not whole: another text may do something else there, and no path shows it. Whether the visit's path did it too.
    pub fn assumed(&self) -> impl Iterator<Item = (&'static str, bool)> {
        let [all, visits] = self.assumed;
        let on_visit = words(visits).map(|what| (what, true));
        on_visit.chain(words(all & !visits).map(|what| (what, false)))
    }

    /// Takes over what the path assumed since it was last asked.
    pub(crate) fn assumes(&mut self, here: &mut Here) {
        let path = Pages::path(&self.world);
        here.way.assumed = self.world.mem.get(path).assumed;
        self.assumed[0] |= here.way.assumed;
        if here.is_visits() {
            self.assumed[1] |= here.way.assumed;
        }
    }

    /// Nothing on the path has settled the question. It goes on with the answer of its examples, and what leads to the other
    /// is sought.
    fn fork(&mut self, here: &mut Here, question: Question, likely: Option<bool>) -> Forked {
        self.assumes(here);
        if !here.is_made_again() && self.fills_item(here, question) {
            return Forked::Anew;
        }
        let number = here.way.questions();
        let place = self.is_asked(here);
        let [no, yes] = [false, true].map(|yes| self.queue.arm(To::Question(place, yes)));
        let arm_of = |answer| if answer { yes } else { no };
        if here
            .others
            .get(number)
            .is_some_and(|other| other.place != place)
        {
            here.from = here.from.min(number);
        }
        let mut outside = Outside::default();
        let mut fact = |yes| match said(self.store, &self.world.mem, question, yes, &mut outside) {
            Said::Fact(fact) => Some(Learned::Text(fact)),
            Said::Value(wanted) => Some(Learned::Value(wanted)),
            Said::Nothing | Said::Untold => None,
        };
        if here.way.composing.of.is_some() {
            let learned = [fact(false), fact(true)];
            let of = |answer: bool| learned[usize::from(answer)].clone();
            let Some(answer) = self.answers_again(here, likely, of) else {
                return Forked::Stops;
            };
            self.tells(answer);
            return Forked::Settled;
        }
        if let Some(replay) = &here.replay {
            if !replay.has_answered(&here.way) {
                drifts(&replay.says(&here.way));
                return Forked::Drifts;
            }
            replay.meets(&here.way, place);
            if let Some(asked) = replay.next(&here.way) {
                let answer = asked.answer;
                let mine = fact(answer);
                if self.queue.has_sides(asked.question) {
                    let last = fact(!answer);
                    self.sides_again(here, asked.question, !answer, likely, last);
                }
                here.way = here.way.with(answer, likely, mine);
                self.tells(answer);
                return Forked::Settled;
            }
            replay.is_over(&mut here.way);
            let parts = replay.parts.clone();
            here.replay = None;
            if let Some(parts) = parts {
                let other = fact(parts.answer);
                self.parts_again(here, likely, other, *parts);
                return Forked::Anew;
            }
        }
        let given = self.is_given(here, question);
        let beside = (here.rank.visitors.map(Visitor::beside))
            .filter(|_| here.way.called().is_none() && given.is_some() && given != likely)
            .filter(|_| self.asks_first(question));
        let round = match &mut here.way.leap {
            Some(leap) if given.is_none() => leap.round(place, likely),
            _ => Round::None,
        };
        let answer = match round {
            Round::Given(answer) => Some(answer),
            Round::Has | Round::None => given.or(likely),
        };
        let answer = answer.unwrap_or_else(|| here.way.goes_round(question, yes));
        let likely = likely.or_else(|| {
            here.is_visits().then(|| {
                // What the visit had has an example, and so has all that is made of it. The path stays the visit's all the same, and takes
                // the arm that any path takes first there.
                renderer_base::dfail!(
                    "the path of the visit is asked about a value that has no example"
                );
                answer
            })
        });
        let (mine, other) = (fact(answer), fact(!answer));
        if matches!(&other, Some(Learned::Text(fact)) if fact.is_refuted()) {
            self.counts.proven += 1;
            here.way = here.way.with(answer, likely, mine);
            self.tells(answer);
            return Forked::Settled;
        }
        let from = Self::asked_beside(here, other.as_ref());
        let mut again = None;
        if here.aim.as_ref().is_some_and(|aim| aim.question == number) {
            let mut aim = here.aim.take().expect("just seen");
            let came = here.way.answered(&aim.before);
            let asks = mine.as_ref().or(other.as_ref());
            if came && aim.is_answered_without(asks) {
                self.counts.solved += 1;
                self.marked += u32::from(!aim.mark.replace(true));
                // This one is another question, and nobody's yet.
                here.from = here.from.min(number);
            } else if came && likely == Some(aim.answer) {
                self.counts.solved += 1;
                self.marked += u32::from(!aim.mark.replace(true));
            } else {
                self.counts.strayed += 1;
                if came && likely.is_some() {
                    // Asked with another text, the question may be about units that were not there before.
                    again = Some(aim);
                } else {
                    self.give(&mut aim);
                }
            }
        }
        // The other sources' part may be missed at a question before that.
        let is_missed = |aim: &mut Aim| {
            let before = aim.before.first(number);
            let of = aim.before.get(number).filter(|_| aim.half.is_some());
            of.is_some_and(|of| likely == Some(!of.answer)) && here.way.answered(&before)
        };
        if let Some(aim) = here.aim.take_if(is_missed) {
            again = Some(aim);
        }
        let arm = here.way.with(!answer, likely, other.clone());
        let arm = Rc::new(arm);
        if let Some(aim) = again {
            let known = aim.free || aim.led > 1;
            self.seek_again((&from, &arm, other.as_ref()), aim);
            if known {
                return Forked::Repeats;
            }
        }
        let member = other.as_ref().and_then(Learned::member);
        if number >= here.from
            && let Some(visitor) = beside.filter(|_| self.kept.parts(place, member, !answer))
        {
            let rank = Rank::of_visitor(visitor, &arm);
            let mut way = (*arm).clone();
            if let Some(member) = member {
                way.lacks.set(member.0, ());
            }
            way.printed = self.pages.interpreter.printed.clone();
            let stand = Stand::beside(self.world.fork(), way, !answer);
            let aim = Self::arm(&from, stand, !answer, rank);
            self.kept.put(aim.arm.expect("just made"));
        } else if number >= here.from {
            let mut rank = here.rank.behind(arm_of(!answer), &arm);
            let mut is_late = false;
            if let Some(leap) = here.way.leap.as_mut().filter(|_| round != Round::None) {
                leap.done += 1;
                is_late = !leap.done.is_power_of_two();
                rank = rank.leaves_loop(leap.done, leap.began);
            }
            let side = Side {
                from,
                root: self.world.fork(),
                printed: self.pages.interpreter.printed.clone(),
                answer: !answer,
                likely,
                last: other,
                rank,
            };
            // One that waits for long is made again: a loop has as many as it goes round.
            self.queue.put(match is_late {
                true => Item::Gone(Gone::of_side(&side).into()),
                false => Item::Side(side.into()),
            });
        }
        here.way = here.way.with(answer, likely, mine);
        self.tells(answer);
        // One that goes on round a loop for more rounds does so at once.
        match number >= here.from && round == Round::None {
            true => Forked::Parted,
            false => Forked::Settled,
        }
    }

    /// The path as it is asked what another goes on from with the other answer, by which that learns this.
    fn asked_beside(here: &mut Here, other: Option<&Learned>) -> Rc<Way> {
        // The first plan of the other side asks it.
        if let Some(Learned::Text(fact)) = other
            && let Some(source) = fact.sources().next().and_then(|of| here.way.source(of))
        {
            source.asked(&here.way.sources);
        }
        // Both are about the same values.
        for held in other.into_iter().flat_map(Learned::held) {
            here.way.know(held);
        }
        Rc::new(here.way.clone())
    }

    /// The path was made again, and comes by a question whose other side may stand where its turn is near.
    fn sides_again(
        &mut self,
        here: &mut Here,
        question: u32,
        answer: bool,
        likely: Option<bool>,
        last: Option<Learned>,
    ) {
        let from = Self::asked_beside(here, last.as_ref());
        let (world, printed) = (&mut self.world, &self.pages.interpreter.printed);
        self.queue.comes_by(question, |gone| {
            let side = Side {
                // Another path may come by, which finds other texts later.
                from: gone.start.at(&from).into(),
                root: world.fork(),
                printed: printed.clone(),
                answer,
                likely,
                last: last.clone(),
                rank: gone.rank.clone(),
            };
            Item::Side(side.into())
        });
    }

    /// The path was made again for the other side of the question that it is asked, which has its turn now.
    fn parts_again(
        &mut self,
        here: &mut Here,
        likely: Option<bool>,
        last: Option<Learned>,
        parts: Parts,
    ) {
        let Parts { answer, rank, .. } = parts;
        let side = Side {
            from: Self::asked_beside(here, last.as_ref()),
            printed: std::mem::take(&mut self.pages.interpreter.printed),
            root: self.leave(),
            answer,
            likely,
            last,
            rank,
        };
        self.queue.put_first(Item::Side(side.into()));
    }

    /// The path that runs is asked its next question, one that it was asked before where it is made again. Where in the page's code that is.
    fn is_asked(&mut self, here: &mut Here) -> (u32, u32) {
        let place = interpret::asks_at(&self.world.mem, &self.world.stack);
        // The browser's own code asks some, outside of any script.
        let place = place.unwrap_or((u32::MAX, 0));
        let before = (here.replay.as_ref()).and_then(|replay| replay.question(&here.way));
        let question = before.unwrap_or_else(|| {
            self.last_question = self.last_question.checked_add(1).expect("2^32 questions");
            self.last_question
        });
        here.way.asks(question, place);
        place
    }

    /// Tells the page the answer that the path goes on with.
    fn tells(&mut self, answer: bool) {
        let path = Pages::path(&self.world);
        self.world.mem.edit(path).answer(answer);
    }

    /// What has the first turn of a side: the search for a text that leads there, or the side itself with its answer given.
    fn opens(&mut self, side: Side) -> Option<Item> {
        let Side {
            from,
            root,
            printed,
            answer,
            likely,
            last,
            rank,
        } = side;
        let mut arm = from.with(answer, likely, last.clone());
        let is_far = arm.leaps();
        let arm = Rc::new(arm);
        let mut way = (*arm).clone();
        way.printed = printed;
        let stand = Stand::beside(root, way, answer);
        let mut aim = Self::arm(&from, stand, answer, rank.clone());
        aim.is_far = is_far;
        if likely == Some(answer) {
            // Its texts have the answer, and the one that was asked went on with the other.
            return aim.arm.take().map(Item::World);
        }
        aim.first = last.as_ref().map(|last| {
            let (path, arm, last) = (from.clone(), arm.clone(), last.clone());
            Rc::new(First { path, arm, last })
        });
        let mut item = self.sought(&from, &arm, last.as_ref(), aim);
        match &mut item {
            Some(Item::World(path)) => path.rank = rank,
            // The side has none of the turns of the search for it.
            Some(Item::Seek(seek)) => {
                let arm = seek.aim.arm.as_mut().expect("it was just made");
                arm.rank = rank.as_it_came();
            }
            _ => {}
        }
        item
    }

    /// The side of a question that the path `from` does not take: with its answer it stands there.
    fn arm(from: &Way, mut stand: Stand, answer: bool, rank: Rank) -> Aim {
        let mark = Mark::default();
        stand.way.marks = stand.way.marks.with(mark.clone());
        let arm = Waiting {
            from: from.questions() + 1,
            others: Trail::default(),
            stand,
            aim: None,
            rank: rank.clone(),
        };
        Aim {
            rank,
            question: from.questions(),
            made: from.made.len(),
            asks: None,
            before: from.answers().clone(),
            answer,
            free: from.given() == 0,
            tried: Vec::new(),
            is_far: false,
            led: 0,
            half: None,
            arm: Some(arm.into()),
            first: None,
            mark,
            attack: None,
            fills: None,
        }
    }

    /// Seeks the next text for an aim whose last one led a path astray, by turns from there and from where it was asked first: the
    /// text found may have moved what the question is about, as `?b=&` has no value left that could be an `&`.
    fn seek_again(&mut self, here: (&Rc<Way>, &Rc<Way>, Option<&Learned>), aim: Aim) {
        let (from, way, last) = here;
        match aim.first.clone().filter(|_| aim.led.is_multiple_of(2)) {
            Some(first) => self.seek(&first.path, &first.arm, Some(&first.last), aim),
            None => self.seek(from, way, last, aim),
        }
    }

    fn next_plan(&self, left: &mut Otherwise, arm: &Way) -> Option<Plan> {
        loop {
            if let Some(plan) = left.plans.pop() {
                return Some(plan);
            }
            let last = left.last.as_ref();
            let Some(source) = left.sources.pop() else {
                let half = left.halves.pop()?;
                let last = last.expect("the sources are of a fact");
                left.plans.extend(Plan::half(last, half, &arm.sources));
                continue;
            };
            let last = last.expect("the sources are of a fact");
            let plans = Plan::of(last, source, &arm.sources).into_iter();
            let far = last.farther().filter(|_| left.is_far).map(Rc::new);
            let plans = plans.flat_map(|plan| {
                let far = far.clone().map(|far| plan.wishing(far));
                far.into_iter().chain(self.wished(plan))
            });
            left.plans = plans.collect();
            left.plans.reverse();
        }
    }

    /// Seeks a text that leads the path `from` to the arm `way`, whose last fact this is, or lets the arm run with its answer
    /// given.
    pub(crate) fn seek(&mut self, from: &Rc<Way>, way: &Rc<Way>, last: Option<&Learned>, aim: Aim) {
        let item = self.sought(from, way, last, aim);
        self.puts(item);
    }

    pub(crate) fn is_attackers(&self, way: &Way, source: Name) -> bool {
        way.source(source).is_some_and(|of| of.class.is_attackers())
    }

    /// The sources of the fact, the one that is sought first last: an attacker's before any other, and of `location.href` the query before the path,
    /// of which only the server says whether it has this page.
    pub(crate) fn sources_of(&self, way: &Way, fact: &Fact) -> Vec<Name> {
        let mut sources = fact.each_source();
        sources.reverse();
        sources.sort_by_key(|source| {
            let is_path = is_path(&self.store.text(*source).to_string());
            (self.is_attackers(way, *source), !is_path)
        });
        sources
    }

    fn sought(
        &mut self,
        from: &Rc<Way>,
        way: &Rc<Way>,
        last: Option<&Learned>,
        mut aim: Aim,
    ) -> Option<Item> {
        let last = match last {
            Some(Learned::Value(wanted)) => {
                let literal = match wanted.held.is_of(|source| self.is_status(source)) {
                    true => wanted.status(),
                    false => wanted.literal(aim.is_far),
                };
                let put = literal.and_then(|is| within(from, &wanted.held, is.as_ref()));
                if let Some(Put::Source(_, text)) = &put {
                    self.copied += (text.len() / COPIED) as u64;
                }
                return self.puts_in(put, from.clone(), way.clone(), aim);
            }
            Some(Learned::Text(last)) => Some(last),
            None => None,
        };
        let mut sources = last.map_or_else(Vec::new, |last| self.sources_of(from, last));
        let half = aim.half.take();
        // The others before the one that has its part.
        sources.sort_by_key(|source| Some(*source) != half);
        if aim.attack.is_some() || aim.fills.is_some() {
            sources.retain(|source| self.is_attackers(from, *source));
        }
        let mut otherwise = Otherwise {
            plans: Vec::new(),
            halves: match sources.len() {
                0 | 1 => Vec::new(),
                _ => sources.clone(),
            },
            sources,
            last: last.cloned(),
            is_far: aim.is_far,
        };
        let Some(plan) = self.next_plan(&mut otherwise, way) else {
            return self.given(&mut aim);
        };
        let source = from.source(plan.source).expect("a plan is for a source");
        Some(Item::Seek(Box::new(Seek {
            search: None,
            plan,
            held: source.held.clone(),
            otherwise,
            of: from.clone(),
            arm: way.clone(),
            aim,
        })))
    }
}

/// What a source, or what others make, is to hold.
pub(crate) enum Put {
    Source(Name, Text),
    Made(Fact),
    /// The source, by the units of it that the fact is about and no others.
    Part(Name, Fact),
}

impl Put {
    /// How that is sought from the path on, how where that finds none, the last first, and what the source holds until it is
    /// found.
    fn plan(self, from: &Way) -> Option<(Plan, Vec<Plan>, Text)> {
        match self {
            Put::Source(source, text) => Some((Plan::ready(source), Vec::new(), text)),
            Put::Made(fact) => {
                let mut plans = Plan::only(fact, &from.sources)?;
                let plan = plans.pop()?;
                let held = from.source(plan.source)?.held.clone();
                Some((plan, plans, held))
            }
            Put::Part(source, fact) => {
                let held = from.source(source)?.held.clone();
                Some((Plan::alone(source, fact, &from.sources)?, Vec::new(), held))
            }
        }
    }
}

/// Whether the path found all that it was to find, and that is what the visit finds.
pub(crate) fn is_visits(way: &Way) -> bool {
    Marks::of(way) == Marks::default() && !way.has_acts() && way.later.is_over()
}

/// The JSON that the value stands in with another one there, or with none, as a text of what it is made of.
fn within(way: &Way, value: &Held, literal: Option<&Text>) -> Option<Put> {
    let literal: Option<Vec<u16>> = literal.map(|text| text.units().collect());
    let json = way.made(&value.steps)?;
    let json = match (value.is_name, literal) {
        (true, Some(name)) => json::renamed(&json, &value.pointer, &name)?,
        (_, literal) => json::with(&json, &value.pointer, literal.as_deref())?,
    };
    let json = Text::from_units(&json);
    if let [Step::Of(source)] = value.steps[..] {
        return Some(Put::Source(source, json));
    }
    Some(Put::Made(Fact {
        test: Test::Equal(json),
        yes: true,
        given: true,
        holds: Holds::AtHand,
        steps: value.steps.clone(),
        number: None,
        pattern: None,
        held: Vec::new(),
    }))
}

/// How many units of a text are copied for one unit of work.
const COPIED: usize = 64;

fn search(plan: &Plan, held: &Text, arm: &Way, aim: &Aim, work: &mut Work) -> Search {
    let questions = plan.questions(held, &arm.sources, &aim.tried);
    // Each has the text once.
    work.charge((questions.len() * (1 + held.len() / COPIED)) as u64);
    let search = Search::new(Alphabet::any(), questions);
    // The part that is found first has it, and the others are to lead there.
    let has = |payload: &Text| {
        let [held, payload] = [held, payload].map(|of| of.units().collect::<Vec<u16>>());
        held.windows(payload.len().max(1)).any(|of| of == payload)
    };
    // JSON that is sought as a whole holds the payload, spelled as the source has it.
    match aim.attack.as_ref().filter(|_| !plan.says_all()) {
        Some(attack) if !has(&attack.payload) => search.with_payload(attack.payload.clone()),
        _ => search,
    }
}

/// What came of a question that nothing on the path had settled.
enum Forked {
    /// It has its answer, and the other is another path's or was before.
    Settled,
    /// It has its answer, and the other is a path of its own now.
    Parted,
    /// The path only repeats the one that it was led away from.
    Repeats,
    /// It went back, and goes on from there as another.
    Anew,
    /// It is made again and did not go the way that it went.
    Drifts,
    /// It makes a request again, and nothing says which way that goes from here.
    Stops,
}

/// The path that runs.
pub(crate) struct Here {
    pub way: Way,
    /// The answers it is told until it stands where it stood.
    replay: Option<Rc<Replay>>,
    owed: u64,
    pub(crate) from: u32,
    others: Trail<Answered>,
    pub aim: Option<Aim>,
    pub rank: Rank,
    /// Whether it came to code or made a request in this turn that no path had.
    pub(crate) brings: bool,
    /// Whether it went on by its own clock in this turn, or had the answer to a request that it had made before.
    pub(crate) ticks: bool,
    /// The work of its turn before it rested in it.
    before: u64,
    /// How many tasks have to have begun until it is looked at again whether somebody may do something.
    pub(crate) looked: u32,
}

impl Here {
    /// The next answer to a request that the path had when it stood where it is to stand again.
    pub fn given_next(&self) -> Option<Given> {
        if self.way.composing.of.is_some() {
            return self.way.composing.given_next(&self.way.requests);
        }
        let next = self.replay.as_ref()?.given(&self.way)?;
        self.way.requests.has_open(next.id()).then_some(next)
    }

    /// The path is made again, and has an answer next to a request that its page did not make by now.
    pub fn awaits_request(&self) -> Option<Given> {
        let next = self.replay.as_ref()?.given(&self.way)?;
        (!self.way.requests.has_open(next.id())).then_some(next)
    }

    /// Whether it is the path that a visit takes, as it goes the first time: the one of neither of [`Marks`].
    pub fn is_visits(&self) -> bool {
        let is_its = Marks::of(&self.way) == Marks::default() && !self.way.has_acts();
        is_its && !self.way.is_led && !self.is_made_again()
    }

    /// The last station on the way to where it was, as long as it is made again.
    pub fn last_station(&self) -> Option<&Rc<Station>> {
        self.replay.as_ref()?.station.as_ref()
    }

    pub fn says_replay(&self) -> String {
        let replay = self.replay.as_ref();
        replay.map_or_else(String::new, |replay| replay.says(&self.way))
    }

    /// Whether the path does not stand yet where it stood.
    pub fn is_made_again(&self) -> bool {
        if self.way.composing.of.is_some() {
            return true;
        }
        let replay = self.replay.as_ref();
        replay.is_some_and(|replay| !replay.is_there(&self.way))
    }

    /// The attack whose text leads the path.
    pub fn attack(&self) -> Option<&Attack> {
        self.aim.as_ref()?.attack.as_ref()
    }
}
