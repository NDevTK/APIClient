//! What the driver knows of a path beside its world. The two sides of a fork share all of it but the last question.

use crate::fact::Fact;
use crate::network::Requests;
use crate::trail::Trail;
use renderer_base::Text;
use renderer_heap::Root;
use renderer_js::store::Name;
use renderer_page::source::Class;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The world as it stood at a path's first read of a source, before the read took anything.
pub(crate) struct Read {
    /// Taken only while a fork of it is made.
    pub root: RefCell<Option<Root>>,
    /// What the path was then.
    pub way: Way,
}

/// A source that a path has read.
#[derive(Clone)]
pub(crate) struct Source {
    pub name: Name,
    /// What it holds on this path.
    pub held: Text,
    /// What it held on the visit.
    pub visit: Text,
    /// Whether an attacker sets it.
    pub class: Class,
    /// What the path was asked of that. A fact about two sources is in the list of each.
    pub facts: Trail<Rc<Fact>>,
    /// A digest of what it was asked and answered, in order.
    pub asked: u64,
    pub read: Rc<Read>,
}

/// Whether a text has led a path to an arm that runs, or waits, with its answer given: one that then goes everywhere the arm
/// would.
pub(crate) type Mark = Rc<Cell<bool>>;

#[derive(Clone, Default)]
pub(crate) struct Way {
    /// In the order they were read, which is a few.
    pub sources: Vec<Source>,
    /// What it is to find at the first read of others.
    pub later: Vec<(Name, Text)>,
    /// The questions it was asked that nothing on it had settled: how many, and what it answered.
    questions: u32,
    answers: Trail<bool>,
    /// How many of the answers are not those of its texts: see [`Way::with`].
    given: u32,
    /// The arms it comes from.
    pub marks: Trail<Mark>,
    pub printed: Vec<String>,
    /// What the page did on it.
    pub work: u64,
    /// What it took for the example's sake, unasked: see `renderer_js::assumed`.
    pub assumed: u64,
    pub requests: Requests,
    /// The last that it came to and that is not built, where it went on without it.
    pub missed: Option<&'static str>,
}

impl Way {
    /// The path behind its next question, which it answered so. `likely` is the answer that its own operations give for its
    /// texts: any other was given to it, and here is the only place where an answer is added, so that none is without that.
    #[must_use]
    pub fn with(&self, yes: bool, likely: Option<bool>, fact: Option<Fact>) -> Way {
        let given = likely != Some(yes);
        let mut way = self.clone();
        way.questions += 1;
        way.answers = self.answers.with(yes);
        way.given += u32::from(given);
        if let Some(mut fact) = fact {
            (fact.given, fact.number) = (given, Some(self.questions));
            way.learn(fact);
        }
        way
    }

    /// The path with one more thing to be sought of its texts, which they do not have.
    #[must_use]
    pub fn seeking(&self, mut fact: Fact) -> Way {
        fact.given = true;
        let mut way = self.clone();
        way.learn(fact);
        way
    }

    fn learn(&mut self, fact: Fact) {
        let fact = Rc::new(fact);
        for source in &mut self.sources {
            if fact.is_about(source.name) {
                source.facts = source.facts.with(fact.clone());
                source.asked = fact.digest(source.asked);
            }
        }
    }

    /// The sources that are no attacker's and hold another text than on the visit.
    pub fn others(&self) -> impl Iterator<Item = &Source> {
        let changed = |of: &&Source| !of.class.is_attackers() && of.held != of.visit;
        self.sources.iter().filter(changed)
    }

    /// The path as a visit of the page, if it is one.
    pub fn unforced(&self) -> Option<Unforced<'_>> {
        (self.given == 0).then_some(Unforced(self))
    }

    /// The path before its first step, which is to find these texts.
    pub fn start(&self, later: Vec<(Name, Text)>) -> Way {
        let marks = self.marks.clone();
        Way {
            marks,
            later,
            ..Way::default()
        }
    }

    /// Lets the worlds go that stand at its reads: what goes back there runs from the start.
    pub fn let_go(&self) {
        for of in &self.sources {
            of.read.root.borrow_mut().take();
        }
    }

    pub fn source(&self, name: Name) -> Option<&Source> {
        self.sources.iter().find(|source| source.name == name)
    }

    pub fn questions(&self) -> u32 {
        self.questions
    }

    pub fn given(&self) -> u32 {
        self.given
    }

    /// Whether the path has these answers and no more.
    pub fn answered(&self, answers: &Trail<bool>) -> bool {
        self.answers.iter().eq(answers.iter())
    }

    pub fn answers(&self) -> &Trail<bool> {
        &self.answers
    }

    pub fn is_replaced(&self) -> bool {
        self.marks.iter().any(|mark| mark.get())
    }
}

/// A path on which every answer was the page's own for the texts it found: what a page does that finds these texts. Only
/// [`Way::unforced`] makes one, and a finding is made of nothing else.
pub(crate) struct Unforced<'a>(&'a Way);

impl Unforced<'_> {
    /// The sources whose texts an attacker has to set for it, or `None` where one that is not theirs to set differs from the
    /// visit's.
    pub fn attack(&self) -> Option<Vec<&Source>> {
        let others = self.0.sources.iter().filter(|of| of.held != of.visit);
        others
            .map(|of| of.class.is_attackers().then_some(of))
            .collect()
    }
}
