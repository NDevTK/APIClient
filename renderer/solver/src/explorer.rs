//! Runs the worlds a script's questions lead to.
//!
//! What waits stands in a queue and is taken in turn for a quantum of work: a world, or a search for a text that leads one.
//! Behind all of it come the searches for an arm to which two texts have not led: `h.slice(-1) === 'ab'` finds a longer text
//! each time, and no fact says that none leads there.
//! That order is a placeholder for the scheduler's (docs/spec/scheduler.md).

use crate::fact::{Fact, Said, said};
use crate::plan::Plan;
use crate::trail::Trail;
use crate::way::{Mark, Read, Source, Way};
use renderer_base::{Text, Work};
use renderer_heap::{Root, Value, World};
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::machine;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{Path, Question};
use renderer_string_domain::{Alphabet, Answer, Search};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

/// A path that waits.
struct Waiting {
    root: Root,
    way: Way,
    /// The first question whose other answer is this path's to seek: those before are another's.
    from: u32,
    aim: Option<Aim>,
}

/// Why a text was given: the path is to come to the question numbered so with these answers, and to have this one there by
/// itself. Where it does not, the arm runs with the answer given to it, if it has not yet.
struct Aim {
    question: u32,
    before: Trail<bool>,
    answer: bool,
    /// Whether the path that was asked there was given no answer.
    free: bool,
    /// The texts that were tried for it.
    tried: Vec<(Name, Text)>,
    arm: Option<Box<Waiting>>,
    mark: Mark,
}

impl Aim {
    fn has_tried(&self, source: Name, text: &Text) -> bool {
        self.tried
            .iter()
            .any(|tried| tried.0 == source && tried.1 == *text)
    }
}

/// A search for the text that leads to an arm, a part of it at a time.
struct Seek {
    /// For the plan's next part.
    search: Search,
    plan: Plan,
    /// What the plan's source holds, with the parts that were found.
    held: Text,
    /// What is sought where the plan's text is not found, the last first.
    otherwise: Vec<Plan>,
    /// The path that goes back, and the arm whose answers are sought.
    of: Way,
    arm: Way,
    aim: Aim,
}

enum Item {
    World(Box<Waiting>),
    Seek(Box<Seek>),
}

/// How a path ended.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct End {
    /// What it printed.
    pub printed: Vec<String>,
    /// What each source it read held, by the source's name.
    pub held: Vec<(String, String)>,
    /// How many answers it was given that its own operations do not give for these texts. A path with none is one that a page
    /// runs which finds these texts.
    pub given: u32,
    /// Whether nothing caught what it threw.
    pub threw: bool,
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
}

/// What still waits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Waits {
    Nothing,
    /// Nothing but searches for arms that ran with their answers given, after so many texts that led elsewhere.
    Again(usize),
    New,
}

pub struct Explorer<'s> {
    store: &'s Store,
    interpreter: Interpreter<'s>,
    world: World,
    /// The empty world that stands where a path runs while none does.
    empty: Option<Root>,
    queue: VecDeque<Item>,
    again: VecDeque<Box<Seek>>,
    pub ended: Vec<End>,
    pub counts: Counts,
}

impl<'s> Explorer<'s> {
    /// Explores what the script does whose code has this number in the store.
    pub fn new(store: &'s Store, code: u32) -> Explorer<'s> {
        let mut interpreter = Interpreter::new(store);
        interpreter.asks_sources = true;
        let mut world = World::new(&renderer_js::heap());
        let empty = world.fork();
        let path = interpreter.path(&mut world.mem);
        world.set_anchor(path);
        interpreter.enter(&mut world.mem, &mut world.stack, path, code);
        let root = world.switch(empty);
        let first = Waiting {
            root,
            way: Way::default(),
            from: 0,
            aim: None,
        };
        Explorer {
            store,
            interpreter,
            world,
            empty: None,
            queue: [Item::World(first.into())].into(),
            again: VecDeque::new(),
            ended: Vec::new(),
            counts: Counts::default(),
        }
    }

    /// Takes the next in turn on by as much work. What still waits.
    pub fn turn(&mut self, quantum: u32) -> Waits {
        let mut work = Work::new(quantum);
        let again = || Some(Item::Seek(self.again.pop_front()?));
        match self.queue.pop_front().or_else(again) {
            None => {}
            Some(Item::World(waiting)) if waiting.way.is_replaced() => {}
            Some(Item::Seek(seek)) if seek.of.is_replaced() => {}
            Some(Item::World(waiting)) => self.run(waiting, &mut work),
            Some(Item::Seek(seek)) => self.search(seek, &mut work),
        }
        match self.again.front() {
            _ if !self.queue.is_empty() => Waits::New,
            Some(seek) => Waits::Again(seek.aim.tried.len()),
            None => Waits::Nothing,
        }
    }

    /// Puts a search where it waits.
    fn wait(&mut self, mut seek: Box<Seek>) {
        if seek.aim.tried.len() < 2 {
            self.queue.push_back(Item::Seek(seek));
        } else {
            self.give(&mut seek.aim);
            self.again.push_back(seek);
        }
    }

    fn search(&mut self, mut seek: Box<Seek>, work: &mut Work) {
        match seek.search.step(work) {
            // The arm does not wait for its text: it goes on without an example, and once more if one is found.
            Answer::More => {
                self.give(&mut seek.aim);
                return self.wait(seek);
            }
            Answer::Text(text) => {
                seek.held = seek.plan.found(&seek.held, &text);
                if !seek.plan.is_at_end() {
                    seek.search = search(&seek.plan, &seek.held, &seek.arm);
                    return self.wait(seek);
                }
                if !seek.aim.has_tried(seek.plan.source, &seek.held) {
                    return self.lead(*seek);
                }
            }
            Answer::None if seek.plan.proves => {
                if cfg!(debug_assertions) {
                    self.refute(&seek);
                }
                self.counts.proven += 1;
                return;
            }
            Answer::None | Answer::Unproven => {}
        }
        match seek.otherwise.pop() {
            None => self.give(&mut seek.aim),
            Some(plan) => {
                let source = seek.of.source(plan.source);
                seek.held = source.expect("a plan is for a source").held.clone();
                seek.search = search(&plan, &seek.held, &seek.arm);
                seek.plan = plan;
                self.wait(seek);
            }
        }
    }

    /// Lets the arm run with its answer given.
    fn give(&mut self, aim: &mut Aim) {
        if let Some(arm) = aim.arm.take() {
            self.counts.given += 1;
            self.queue.push_back(Item::World(arm));
        }
    }

    /// Goes back to where the source was read and on with the text that was found.
    fn lead(&mut self, seek: Seek) {
        let Seek {
            plan: Plan { source, .. },
            held,
            of,
            mut aim,
            ..
        } = seek;
        aim.tried.push((source, held.clone()));
        let (root, way) = self.back(&of, source, held);
        let from = aim.question + 1;
        self.queue.push_back(Item::World(Box::new(Waiting {
            root,
            way,
            from,
            aim: Some(aim),
        })));
    }

    /// The path `of` as it stands at its read of the source, where it finds this text.
    fn back(&mut self, of: &Way, source: Name, held: Text) -> (Root, Way) {
        let read = of.source(source).expect("a plan is for a source");
        let read = read.read.clone();
        let kept = read.root.borrow_mut().take();
        self.enter(kept.expect("a read's world is kept as long as a path knows of it"));
        let other = self.world.fork();
        self.find(held.clone());
        let root = self.leave();
        *read.root.borrow_mut() = Some(other);
        let mut way = read.way.clone();
        // The sources it read later hold what the path found there, not what they held on the visit.
        let later = of.sources.iter().map(|of| (of.name, of.held.clone()));
        let later = later.filter(|(other, _)| *other != source && way.source(*other).is_none());
        way.later = later.collect();
        way.sources.push(Source {
            name: source,
            held,
            facts: Trail::default(),
            read,
        });
        (root, way)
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
            let comes = self.comes(seek, held.clone());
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
        let printed = std::mem::take(&mut self.interpreter.printed);
        let (root, way) = self.back(&seek.of, seek.plan.source, held);
        let mut here = Here {
            way,
            from: u32::MAX,
            aim: None,
        };
        self.enter(root);
        let mut work = Work::new(1 << 16);
        let comes = loop {
            let path = self.world.anchor::<Path>();
            let world = &mut self.world;
            match self
                .interpreter
                .run(&mut world.mem, &mut world.stack, path, &mut work)
            {
                Rest::Full => self.world.collect(),
                Rest::Missing(code) => renderer_js::make(self.store, code, u32::MAX >> 1),
                Rest::Source { source, example } => self.read(&mut here, source, example),
                Rest::Fork { likely, .. } if here.way.questions() == seek.aim.question => {
                    break here.way.answered(&seek.aim.before) && likely == Some(seek.aim.answer);
                }
                Rest::Fork { likely, .. } => {
                    let Some(answer) = likely else { break false };
                    here.way = here.way.with(answer, likely, None);
                    let path = self.world.anchor::<Path>();
                    self.world.mem.edit(path).answer(answer);
                }
                Rest::Quantum | Rest::Done(_) | Rest::Thrown(_) => break false,
            }
        };
        drop(self.leave());
        self.interpreter.printed = printed;
        comes
    }

    fn enter(&mut self, root: Root) {
        self.empty = Some(self.world.switch(root));
    }

    fn leave(&mut self) -> Root {
        let empty = self.empty.take().expect("a world is left that was entered");
        self.world.switch(empty)
    }

    fn run(&mut self, waiting: Box<Waiting>, work: &mut Work) {
        let Waiting {
            root,
            way,
            from,
            aim,
        } = *waiting;
        let mut here = Here { way, from, aim };
        self.enter(root);
        self.interpreter.printed = std::mem::take(&mut here.way.printed);
        let threw = loop {
            let path = self.world.anchor::<Path>();
            match self
                .interpreter
                .run(&mut self.world.mem, &mut self.world.stack, path, work)
            {
                Rest::Full => self.world.collect(),
                Rest::Quantum => {
                    here.way.printed = std::mem::take(&mut self.interpreter.printed);
                    let root = self.leave();
                    let Here { way, from, aim } = here;
                    self.queue.push_back(Item::World(Box::new(Waiting {
                        root,
                        way,
                        from,
                        aim,
                    })));
                    return;
                }
                Rest::Missing(code) => {
                    // Residual: the function is compiled in one go. A compiler that rests is an item of the queue once the
                    // scheduler orders it; until then a function of megabytes holds every world up when it is first called.
                    renderer_js::make(self.store, code, u32::MAX >> 1);
                }
                Rest::Fork {
                    question, likely, ..
                } => {
                    if !self.fork(&mut here, question, likely) {
                        drop(self.leave());
                        return;
                    }
                }
                Rest::Source { source, example } => self.read(&mut here, source, example),
                Rest::Done(_) => break false,
                Rest::Thrown(_) => break true,
            }
        };
        drop(self.leave());
        let name = |name: &Name| self.store.text(*name).to_string();
        self.ended.push(End {
            printed: std::mem::take(&mut self.interpreter.printed),
            held: here
                .way
                .sources
                .iter()
                .map(|source| (name(&source.name), source.held.to_string()))
                .collect(),
            given: here.way.given(),
            threw,
        });
        if let Some(mut aim) = here.aim {
            // It ended before the question it was led to.
            self.counts.strayed += 1;
            self.give(&mut aim);
        }
    }

    /// The path reads a source: the first time it keeps the world as it stands, and later finds what it found then.
    ///
    /// Residual: a source that holds a text is taken never to hold anything else. A source that may hold nothing, such as an
    /// item of the storage, forks here into that world and one with a text, with the diff that names the page's sources;
    /// until then a proof that no text leads to an arm would leave out `null`.
    fn read(&mut self, here: &mut Here, source: Name, example: Value) {
        if let Some(known) = here.way.source(source) {
            self.find(known.held.clone());
            return;
        }
        if !text::is_text(example) {
            return;
        }
        let mut way = here.way.clone();
        way.printed = self.interpreter.printed.clone();
        let root = RefCell::new(Some(self.world.fork()));
        let read = Rc::new(Read { root, way });
        let later = here.way.later.iter().position(|later| later.0 == source);
        let held = match later {
            Some(at) => {
                let (_, text) = here.way.later.swap_remove(at);
                self.find(text.clone());
                text
            }
            None => text::whole(self.store, &self.world.mem, example),
        };
        here.way.sources.push(Source {
            name: source,
            held,
            facts: Trail::default(),
            read,
        });
    }

    /// The read that rests finds this text.
    fn find(&mut self, text: Text) {
        let text = Value::name(self.store.intern(text).0);
        machine::give(&mut self.world.stack, text);
    }

    /// Nothing on the path has settled the question. It goes on with the answer of its examples, and what leads to the other
    /// is sought. Whether the path goes on: it does not where it only repeats the one it was led away from.
    fn fork(&mut self, here: &mut Here, question: Question, likely: Option<bool>) -> bool {
        let number = here.way.questions();
        let answer = likely.unwrap_or(true);
        let mut again = None;
        if here.aim.as_ref().is_some_and(|aim| aim.question == number) {
            let mut aim = here.aim.take().expect("just seen");
            let came = here.way.answered(&aim.before);
            if came && likely == Some(aim.answer) {
                self.counts.solved += 1;
                aim.mark.set(true);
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
        let fact = |yes| match said(self.store, &self.world.mem, question, yes) {
            Said::Fact(fact) => Some(fact),
            Said::Nothing | Said::Untold => None,
        };
        let (mine, other) = (fact(answer), fact(!answer));
        let arm = here.way.with(!answer, likely, other.clone());
        if let Some(aim) = again {
            let known = aim.free || aim.tried.len() > 1;
            self.seek(&here.way, &arm, other.as_ref(), aim);
            if known {
                return false;
            }
        }
        if number >= here.from {
            let aim = self.arm(&here.way, arm.clone(), !answer);
            self.seek(&here.way, &arm, other.as_ref(), aim);
        }
        here.way = here.way.with(answer, likely, mine);
        let path = self.world.anchor::<Path>();
        self.world.mem.edit(path).answer(answer);
        true
    }

    /// The side of a question that the path `from` does not take: with its answer it is `way`.
    fn arm(&mut self, from: &Way, mut way: Way, answer: bool) -> Aim {
        let other = self.world.fork();
        let mine = self.world.switch(other);
        let path = self.world.anchor::<Path>();
        self.world.mem.edit(path).answer(answer);
        let root = self.world.switch(mine);
        let mark = Mark::default();
        way.marks = way.marks.with(mark.clone());
        way.printed = self.interpreter.printed.clone();
        let arm = Waiting {
            root,
            from: way.questions(),
            way,
            aim: None,
        };
        Aim {
            question: from.questions(),
            before: from.answers().clone(),
            answer,
            free: from.given() == 0,
            tried: Vec::new(),
            arm: Some(arm.into()),
            mark,
        }
    }

    /// Seeks a text that leads the path `from` to the arm `way`, whose last fact this is, or lets the arm run with its answer
    /// given.
    fn seek(&mut self, from: &Way, way: &Way, last: Option<&Fact>, mut aim: Aim) {
        let plans = last.map(|last| Plan::all(last, &way.sources));
        let mut otherwise = plans.unwrap_or_default();
        otherwise.reverse();
        let Some(plan) = otherwise.pop() else {
            self.give(&mut aim);
            return;
        };
        let source = from.source(plan.source).expect("a plan is for a source");
        self.wait(Box::new(Seek {
            search: search(&plan, &source.held, way),
            plan,
            held: source.held.clone(),
            otherwise,
            of: from.clone(),
            arm: way.clone(),
            aim,
        }));
    }
}

fn search(plan: &Plan, held: &Text, arm: &Way) -> Search {
    Search::new(Alphabet::any(), plan.questions(held, &arm.sources))
}

/// The path that runs.
struct Here {
    way: Way,
    from: u32,
    aim: Option<Aim>,
}
