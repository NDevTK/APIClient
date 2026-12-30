//! From the facts of a path to searches for a text: which units of which source are sought, and what every fact says of them.

use crate::attack;
use crate::fact::{Fact, Step};
use crate::groups::{Content, Group};
use crate::shorter::respelled;
use crate::sources::{Source, Sources};
use crate::trail::Trail;
use renderer_base::{Text, decode};
use renderer_js::builtins::text::in_case;
use renderer_js::origin::{ALL, Bound, Cutting, Places};
use renderer_js::store::Name;
use renderer_js::unknown::Holds;
use renderer_string_domain::{Cut, Question, Split, Stage, Test, is_counted};
use std::cell::Ref;
use std::rc::Rc;

/// Some units of what a source holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Part {
    from: u32,
    to: u32,
}

impl Part {
    /// What stands in its place in `text`, where that is `held` but for the part.
    fn of(self, held: &Text, text: &Text) -> Option<Text> {
        let (held, text): (Vec<u16>, Vec<u16>) = (held.units().collect(), text.units().collect());
        let (before, after) = (&held[..self.from as usize], &held[self.to as usize..]);
        let inside = text.strip_prefix(before)?.strip_suffix(after)?;
        Some(Text::from_units(inside))
    }

    fn is_apart(self, other: Part) -> bool {
        self.to <= other.from || other.to <= self.from
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// Seeks the units the last fact is about, and those of every other fact that the source's text does not have, one after
    /// the other. All other units stay as they are, for what the page asked and no fact says.
    Parts,
    /// Seeks the whole text with every fact.
    Whole,
    /// The same with the facts alone that hold for every text. What the others say of another one, only the page itself shows.
    ForEvery,
}

/// What a plan has to know of all that a path was asked of a source, put together as far as one was made: a plan may be made at every
/// question, and going through all before it would take the path the square of their count.
#[derive(Clone)]
pub(crate) struct Asked {
    /// How many of the facts went into it.
    facts: u32,
    /// Whether each fact that says something the domain asks holds for every text.
    every: bool,
    /// The units that each fact is about whose answer was given to the path, the last fact first.
    given: Trail<Part>,
}

impl Default for Asked {
    fn default() -> Asked {
        Asked {
            facts: 0,
            every: true,
            given: Trail::default(),
        }
    }
}

impl Asked {
    /// With one more fact about the source. What the sources of a path hold stays what it is.
    fn put(&mut self, fact: &Fact, source: &Source, of: &Sources) {
        if !fact.given && !self.every {
            return;
        }
        // One that says nothing the domain asks leaves more texts, never fewer.
        let sought = Sought::of(fact, source.name, source.whole(), &source.held, of);
        if let Some(sought) = sought {
            self.every &= sought.holds == Holds::ForEvery;
            if fact.given {
                self.given = self.given.with(sought.run);
            }
        }
    }
}

/// Letters and digits, which every pattern of a value takes and no escape has.
const STAND_IN: &str = "z7q";

/// What is sought so that a source's text has every answer of a path.
#[derive(Clone, Debug)]
pub(crate) struct Plan {
    pub source: Name,
    kind: Kind,
    /// Those that are still to be found, apart from each other and the first last, so that a text of another length moves none
    /// of them.
    left: Vec<Part>,
    /// Whether finding none proves that no text leads there, whatever the other sources hold.
    pub proves: bool,
    /// The one thing that is asked, for a source whose text is to make a given one: with that all other facts are given.
    only: Option<Rc<Fact>>,
    /// But for what the path was asked of other parts of the source, as another parameter of its query.
    keeps_others: bool,
    /// What goes into the place of `STAND_IN`, which `only` asks for: a long text costs the search a step at each unit, for each way that the rest of
    /// the source may go.
    stands_for: Option<Text>,
    /// What is asked beside, though no path has to have it: another plan seeks without.
    wish: Option<Rc<Fact>>,
    /// What this source has to hold so that the last fact holds once the others that it is about are found behind it. It is asked in the place of that,
    /// and no fact that another source has a part in is.
    first: Option<Rc<Fact>>,
}

impl Plan {
    /// Seeks nothing: the text is found.
    pub fn ready(source: Name) -> Plan {
        Plan {
            source,
            kind: Kind::Whole,
            left: Vec::new(),
            proves: false,
            only: None,
            keeps_others: false,
            stands_for: None,
            wish: None,
            first: None,
        }
    }

    /// The same with this beside.
    pub fn wishing(&self, wish: Rc<Fact>) -> Plan {
        Plan {
            proves: false,
            wish: Some(wish),
            ..self.clone()
        }
    }

    /// Seeks the text of the first source of the fact, by one plan after the other, the last first: with what the path was asked of other parts of the
    /// source, as an address spells the text and however it is, and with nothing but the fact and what the source can hold.
    pub fn only(fact: Fact, of: &Sources) -> Option<Vec<Plan>> {
        let source = fact.sources().next()?;
        let to = self::source(of, source).held.len() as u32;
        let stands_for = match &fact.test {
            Test::Equal(text) if fact.yes => attack::in_address(text, &fact.steps),
            _ => None,
        };
        let stands_in = stands_for.map(|spelled| {
            let test = Test::Equal(Text::from(STAND_IN));
            let fact = Fact {
                test,
                ..fact.clone()
            };
            (fact, Some(spelled))
        });
        let plan = |fact: Fact, keeps_others, stands_for| Plan {
            source,
            kind: Kind::Whole,
            left: vec![Part { from: 0, to }],
            proves: false,
            only: Some(Rc::new(fact)),
            keeps_others,
            stands_for,
            wish: None,
            first: None,
        };
        let mut plans = vec![plan(fact.clone(), false, None), plan(fact, true, None)];
        plans.extend(stands_in.map(|(fact, spelled)| plan(fact, true, spelled)));
        Some(plans)
    }

    /// What the source holds with the text that the fact says in the place of the one at hand, spelled as an address has it, where nothing is sought.
    pub fn in_place(fact: &Fact, of: &Sources) -> Option<(Name, Text)> {
        let name = fact.sources().next()?;
        let Test::Equal(text) = &fact.test else {
            return None;
        };
        let source = source(of, name);
        let sought = Sought::of(fact, name, source.whole(), &source.held, of)?;
        let mut plan = Plan {
            left: vec![sought.run],
            ..Plan::ready(name)
        };
        let spelled = attack::in_address(text, &fact.steps)?;
        Some((name, plan.found(&source.held, &spelled)))
    }

    /// The same for the units alone of this source that the fact is about: all around them stays as the path has it.
    pub fn alone(name: Name, fact: Fact, of: &Sources) -> Option<Plan> {
        let source = source(of, name);
        let sought = Sought::of(&fact, name, source.whole(), &source.held, of)?;
        Some(Plan {
            source: name,
            kind: Kind::Parts,
            left: vec![sought.run],
            proves: false,
            only: Some(Rc::new(fact)),
            keeps_others: false,
            stands_for: None,
            wish: None,
            first: None,
        })
    }

    /// What is sought for the last fact in one of the sources it is about, one plan after the other, the others staying as they are.
    ///
    /// Residual: of a pair of texts that leads there only together the first is found where a text is compared that the page's own units part (see
    /// `parted.rs`), and else the arm runs with its answer given. The diff that seeks the texts of a fact's sources at once finds it; the tests over
    /// scripts made by chance count such pages.
    pub fn of(fact: &Fact, name: Name, of: &Sources) -> Vec<Plan> {
        let source = source(of, name);
        let whole = source.whole();
        let Some(sought) = Sought::of(fact, name, whole, &source.held, of) else {
            return Vec::new();
        };
        let mut parts = vec![sought.run];
        let last = sought.holds;
        let asked = source.asked(of);
        let all = asked.every;
        for run in asked.given.iter() {
            let is_new = |part: &Part| part.is_apart(*run) && part != run;
            if parts.iter().all(is_new) {
                parts.push(*run);
            }
        }
        parts.sort_by_key(|part| part.from);
        let plan = |kind, left, proves| Plan {
            source: name,
            kind,
            left,
            proves,
            only: None,
            keeps_others: false,
            stands_for: None,
            wish: None,
            first: None,
        };
        let mut plans = Vec::new();
        // One more parameter of a query or a fragment goes behind those that are there, which are found with it anew only where none may stand there.
        let begins = |c: char| source.held.unit(0).map(u32::from) == Some(c.into());
        let is_of_address = begins('?') || begins('#');
        let is_match = |fact: &Fact| fact.yes && matches!(fact.test, Test::Pattern(_));
        let is_asked = |of: &Rc<Fact>| of.number.is_some() && is_match(of);
        if is_of_address && is_match(fact) && parts == [whole] && source.facts.iter().any(is_asked)
        {
            let end = Part {
                from: whole.to,
                to: whole.to,
            };
            plans.push(plan(Kind::Parts, vec![end], false));
        }
        if parts != [whole] {
            plans.push(plan(Kind::Parts, parts, false));
        }
        plans.push(plan(Kind::Whole, vec![whole], all));
        if !all && last == Holds::ForEvery {
            plans.push(plan(Kind::ForEvery, vec![whole], true));
        }
        plans
    }

    /// What is sought where none of those finds a text: the source's own part of one that several have a part in, whatever the others hold.
    pub fn half(last: &Fact, name: Name, of: &Sources) -> Option<Plan> {
        let source = source(of, name);
        let first = last.first(name, source.facts.iter())?;
        Some(Plan {
            source: name,
            kind: Kind::Whole,
            left: vec![source.whole()],
            proves: false,
            only: None,
            keeps_others: false,
            stands_for: None,
            wish: None,
            first: Some(first.into()),
        })
    }

    /// Whether it says the whole text that is to be made of the source, with all that is to be in it.
    pub fn says_all(&self) -> bool {
        let only = self.only.as_deref();
        only.is_some_and(|fact| fact.yes && matches!(fact.test, Test::Equal(_)))
    }

    /// Whether what it seeks is only the source's own part of a text that has others in it.
    pub fn is_half(&self) -> bool {
        self.first.is_some()
    }

    /// Whether what it finds has a text in it that the search did not look at.
    pub fn has_stand_in(&self) -> bool {
        self.stands_for.is_some()
    }

    /// The questions about the next part to be found, where the source holds this text. None of the texts that were tried has it.
    pub fn questions(&self, held: &Text, of: &Sources, tried: &[(Name, Text)]) -> Vec<Question> {
        let part = *self.left.last().expect("a plan that is not at its end");
        let source = source(of, self.source);
        let mut questions = Vec::new();
        let mut lengths: Vec<(Vec<Stage>, u32, u32)> = Vec::new();
        let mut matches: Vec<Matched> = Vec::new();
        let is_of_another = |fact: &Fact, only: &Fact| !fact.steps.starts_with(&only.steps);
        let is_asked = |fact: &&Rc<Fact>| match &self.only {
            Some(only) => fact.number.is_none() || self.keeps_others && is_of_another(fact, only),
            None => true,
        };
        let facts = source.facts.iter().filter(is_asked);
        let is_first = |i: usize, fact: &Fact| {
            let mut sources = fact.sources();
            i > 0 && sources.all(|source| source == self.source)
        };
        let facts = facts.enumerate();
        let facts = facts.filter(|(i, fact)| self.first.is_none() || is_first(*i, fact));
        let beside = [&self.only, &self.first, &self.wish].into_iter().flatten();
        for (i, fact) in facts.chain(beside.map(|fact| (0, fact))) {
            let Some(sought) = Sought::of(fact, self.source, part, held, of) else {
                continue;
            };
            if self.kind == Kind::ForEvery && sought.holds != Holds::ForEvery {
                continue;
            }
            // What the text does not have yet of a part that is found later is not asked.
            let later = self.left.iter().rev().skip(1);
            if fact.given
                && sought.run.is_apart(part)
                && later.into_iter().any(|part| !part.is_apart(sought.run))
            {
                continue;
            }
            // Of what was asked of a group before, and what no pattern says, only the page shows whether another text has it: taken to lie where it does in
            // this one, it would keep the group as it is.
            let is_kept = i > 0 && !sought.groups.0.is_empty();
            if sought.is_of_match(fact, &mut matches) || is_kept || !is_counted(&sought.stages) {
                continue;
            }
            let new = Question {
                test: fact.test.clone(),
                yes: fact.yes,
                stages: sought.stages,
            };
            // A page that goes round for each unit asks at each round whether there is one more: that is one question about its length.
            let within = |of: &Question| match of.test {
                Test::Length { least, most } if of.yes => Some((least, most)),
                Test::Length { least: 0, most } => Some((most.checked_add(1)?, u32::MAX)),
                Test::Length {
                    least,
                    most: u32::MAX,
                } => Some((0, least.checked_sub(1)?)),
                _ => None,
            };
            let Some((least, most)) = within(&new) else {
                questions.push(new);
                continue;
            };
            match lengths
                .iter_mut()
                .find(|(stages, ..)| *stages == new.stages)
            {
                Some((_, low, high)) => (*low, *high) = (least.max(*low), most.min(*high)),
                None => lengths.push((new.stages, least, most)),
            }
        }
        questions.extend(matches.iter().flat_map(Matched::questions));
        questions.extend(lengths.into_iter().map(|(stages, least, most)| {
            // None is in an interval that is empty.
            let test = Test::Length { least, most };
            Question {
                test,
                yes: true,
                stages,
            }
        }));
        if let [part] = self.left[..] {
            let tried = tried.iter().filter(|(source, _)| *source == self.source);
            questions.extend(tried.filter_map(|(_, text)| {
                Some(Question {
                    test: Test::Equal(part.of(held, text)?),
                    yes: false,
                    stages: Vec::new(),
                })
            }));
        }
        questions
    }

    /// What the source holds with `text` in the place of the units that were sought. The plan goes on to the next part.
    pub fn found(&mut self, held: &Text, text: &Text) -> Text {
        let part = self.left.pop().expect("a plan that is not at its end");
        let (from, to) = (part.from as usize, part.to as usize);
        let units = (0..from)
            .chain(to..held.len())
            .filter_map(|at| held.unit(at));
        let mut units: Vec<u16> = units.collect();
        units.splice(from..from, text.units());
        let text = Text::from_units(&units);
        let stands_for = self.stands_for.as_ref();
        let whole = stands_for.map(|of| respelled(&text, &Text::from(STAND_IN), of));
        whole.flatten().unwrap_or(text)
    }

    /// A few units that the facts about the source name, and one that they do not.
    pub fn letters(&self, of: &Sources) -> Vec<u16> {
        let source = source(of, self.source);
        let known = source.facts.iter().flat_map(|fact| {
            let test = match &fact.test {
                Test::Equal(text) | Test::Holds { text, .. } => Some(text),
                _ => None,
            };
            let steps = fact.steps.iter().filter_map(|step| match step {
                Step::Known(text) => Some(text),
                _ => None,
            });
            test.into_iter().chain(steps)
        });
        let mut letters: Vec<u16> = Vec::new();
        for unit in known.flat_map(Text::units) {
            if letters.len() < 4 && !letters.contains(&unit) {
                letters.push(unit);
            }
        }
        letters.extend((0x61..).find(|unit| !letters.contains(unit)));
        letters
    }

    pub fn is_at_end(&self) -> bool {
        self.left.is_empty()
    }
}

impl Source {
    /// What it was asked, with the facts that came since this was asked last. A path that goes on has it for all that part from it.
    pub fn asked(&self, of: &Sources) -> Ref<'_, Asked> {
        let new = self.facts.len() - self.asked.borrow().facts;
        if new > 0 {
            let mut asked = self.asked.borrow_mut();
            let new: Vec<&Rc<Fact>> = self.facts.iter().take(new as usize).collect();
            for fact in new.into_iter().rev() {
                asked.put(fact, self, of);
            }
            asked.facts = self.facts.len();
        }
        self.asked.borrow()
    }

    fn whole(&self) -> Part {
        Part {
            from: 0,
            to: self.held.len() as u32,
        }
    }
}

fn source(of: &Sources, name: Name) -> &Source {
    of.get(name)
        .expect("a text says it came from a source the path has read")
}

/// How the text of a fact comes from the units that are sought.
struct Sought {
    stages: Vec<Stage>,
    /// `ForEvery` where the fact asks this of every text the source may hold, whatever other sources do.
    holds: Holds,
    /// The text as the sources stand, and which units of the source it has there, from the unit numbered `at` on.
    ///
    /// Residual: it is copied whole at each search. The diff that gives the solver's own work a machine does so at the quantum;
    /// until then a question about a text of megabytes holds the driver up for as long.
    units: Vec<u16>,
    /// What comes before these, the innermost first, and behind them: a text that a page puts together piece by piece is copied once, at
    /// the next step that looks at it (see `settle`).
    front: Vec<Vec<u16>>,
    back: Vec<u16>,
    /// Whether they spell the text, so that places in the one are none in the other.
    is_decoded: bool,
    at: u32,
    run: Part,
    /// The groups of matches that it is made of, each a part of the one before, and how many of the stages come before the first.
    groups: (Vec<Rc<Group>>, usize),
}

/// The groups of one match in a text that these stages make, each with what it holds as a part of the pattern, and whether that is the answer yes.
struct Matched {
    stages: Vec<Stage>,
    /// Those that the match was looked for in.
    chain: Vec<Rc<Group>>,
    groups: Vec<(Rc<Group>, Content, bool)>,
}

impl Matched {
    /// One about all that holds of the match, so that one text has it all in its place, and one about each that does not.
    fn questions(&self) -> Vec<Question> {
        let of = |yes, all: &[(&Group, String)]| {
            Group::test(&self.chain, all).map(|test| Question {
                test,
                yes,
                stages: self.stages.clone(),
            })
        };
        let (yes, no): (Vec<_>, Vec<_>) = self.groups.iter().partition(|(.., yes)| *yes);
        let [yes, no] = [yes, no].map(|all| {
            let all = all
                .into_iter()
                .map(|(of, holds, _)| (&**of, of.part(holds)));
            all.collect::<Vec<_>>()
        });
        let each = |all: &[(&Group, String)], yes| {
            let all = all
                .iter()
                .filter_map(|one| of(yes, std::slice::from_ref(one)));
            all.collect::<Vec<_>>()
        };
        let mut questions = match of(true, &yes) {
            Some(all) => vec![all],
            // Of one group more than one thing is asked, or one stands in the other.
            None => each(&yes, true),
        };
        questions.extend(each(&no, false));
        questions
    }
}

impl Sought {
    /// `None` where the text is not made of these units and others that are known.
    fn of(fact: &Fact, name: Name, part: Part, held: &Text, of: &Sources) -> Option<Sought> {
        /// Of a text put together so far.
        enum Made {
            Known(Vec<u16>),
            Sought(Sought),
        }
        let mut made: Vec<Made> = Vec::new();
        for step in fact.steps.iter() {
            let next = match step {
                // Of units that were made the fact holds for the text at hand alone, and so do they.
                Step::Known(text) | Step::Made(text) => Made::Known(text.units().collect()),
                Step::Of(other) if *other != name => {
                    Made::Known(source(of, *other).held.units().collect())
                }
                Step::Of(_) => {
                    let length = held.len() as u32;
                    let units = |from: u32, to: u32| {
                        let units = (from..to).filter_map(|at| held.unit(at as usize));
                        Text::from_units(&units.collect::<Vec<_>>())
                    };
                    let mut sought = Sought {
                        stages: Vec::new(),
                        holds: if fact.sources().all(|source| source == name) {
                            fact.holds
                        } else {
                            Holds::AtHand
                        },
                        units: held.units().collect(),
                        front: Vec::new(),
                        back: Vec::new(),
                        is_decoded: false,
                        at: 0,
                        run: Part {
                            from: 0,
                            to: length,
                        },
                        groups: Default::default(),
                    };
                    sought.stage_around(units(0, part.from), units(part.to, length));
                    Made::Sought(sought)
                }
                Step::Join => match (made.pop()?, made.pop()?) {
                    (Made::Known(right), Made::Known(mut left)) => {
                        left.extend(right);
                        Made::Known(left)
                    }
                    (Made::Known(right), Made::Sought(mut sought)) => {
                        sought.back.extend(right);
                        Made::Sought(sought)
                    }
                    (Made::Sought(mut sought), Made::Known(left)) => {
                        sought.at += left.len() as u32;
                        sought.front.push(left);
                        Made::Sought(sought)
                    }
                    // A text that has the source in two places: what stands in the first is sought, where the second is as it lies in this text. What the
                    // page does with both only the page shows.
                    (Made::Sought(mut again), Made::Sought(mut sought)) if fact.is_first() => {
                        again.settle();
                        sought.back.extend(again.units);
                        sought.holds = Holds::AtHand;
                        Made::Sought(sought)
                    }
                    (Made::Sought(_), Made::Sought(_)) => return None,
                },
                Step::Decode { plus } => match made.pop()? {
                    Made::Known(units) => Made::Known(decode::decoded(units, *plus)?),
                    Made::Sought(sought) => Made::Sought(sought.decoded(*plus)?),
                },
                Step::Case { upper } => match made.pop()? {
                    Made::Known(units) => Made::Known(in_case(&units, *upper)),
                    Made::Sought(sought) => Made::Sought(sought.in_case(*upper)?),
                },
                Step::Group(group) => match made.pop()? {
                    Made::Known(units) => {
                        let (from, count) = group.place(&units).unwrap_or_default();
                        Made::Known(units[from as usize..(from + count) as usize].to_vec())
                    }
                    Made::Sought(mut sought) => {
                        sought.takes(group);
                        Made::Sought(sought)
                    }
                },
                Step::Cut(cutting) => match made.pop()? {
                    Made::Known(units) => {
                        let (start, count) = cutting.of(&units);
                        let from = start as usize;
                        Made::Known(units[from..from + count as usize].to_vec())
                    }
                    Made::Sought(mut sought) => {
                        sought.cut(*cutting);
                        Made::Sought(sought)
                    }
                },
            };
            made.push(next);
        }
        match made.pop() {
            Some(Made::Sought(mut sought)) => {
                sought.settle();
                Some(sought)
            }
            _ => None,
        }
    }

    /// It is this group of the match in what it was. Where a question cannot be asked of the match, it is taken to lie as in the text at hand.
    fn takes(&mut self, group: &Rc<Group>) {
        self.settle();
        let (from, count) = group.place(&self.units).unwrap_or_default();
        let before = self.stages.len();
        // One that is looked for right in another.
        let (all, first) = &self.groups;
        let is_inner = !all.is_empty() && first + all.len() == before && group.at == 0;
        let at_hand = Places::between(Bound::Start(from), Bound::Start(from + count));
        self.cut(Cutting::Places(at_hand));
        self.holds = Holds::AtHand;
        match is_inner {
            true => self.groups.0.push(group.clone()),
            false => self.groups = (vec![group.clone()], before),
        }
    }

    /// Puts what is asked of a group to the match that has it, if a pattern says that.
    fn is_of_match(&self, fact: &Fact, matches: &mut Vec<Matched>) -> bool {
        let (all, before) = (&self.groups.0, self.groups.1);
        let Some((group, chain)) = all.split_last() else {
            return false;
        };
        // No pattern says what is JSON: one that is there may stay as long as it is.
        let may_say = match fact.test {
            Test::Json => fact.yes && self.units.is_empty(),
            _ => true,
        };
        let holds = may_say.then(|| group.holds(fact, &self.stages[before + all.len()..]));
        let Some(holds) = holds.flatten() else {
            return false;
        };
        let mut stages = self.stages[..before].to_vec();
        if all[0].at > 0 {
            let skip = all[0].at;
            stages.push(Stage::Cut(Cut {
                skip,
                ..Cut::default()
            }));
        }
        let is_same = |of: &&mut Matched| {
            of.stages == stages && of.chain == chain && of.groups[0].0.is_beside(group)
        };
        let Some(of) = matches.iter_mut().find(is_same) else {
            matches.push(Matched {
                stages,
                chain: chain.to_vec(),
                groups: vec![(group.clone(), holds, fact.yes)],
            });
            return true;
        };
        // What is asked of the group again is one with what was before, if one says both.
        let mut had = of.groups.iter_mut();
        let both = had.find_map(|(had, of, yes)| {
            let both = of
                .with(&holds)
                .filter(|_| *yes && fact.yes && had == group)?;
            Some((of, both))
        });
        match both {
            Some((of, both)) => *of = both,
            None => of.groups.push((group.clone(), holds, fact.yes)),
        }
        true
    }

    fn stage_around(&mut self, before: Text, after: Text) {
        if !before.is_empty() || !after.is_empty() {
            self.stages.push(Stage::Around(before, after));
        }
    }

    /// Puts what stands around the units to them.
    fn settle(&mut self) {
        if self.front.is_empty() && self.back.is_empty() {
            return;
        }
        let before = std::mem::take(&mut self.front);
        let before: Vec<u16> = before.into_iter().rev().flatten().collect();
        let after = std::mem::take(&mut self.back);
        self.units = [&before[..], &self.units[..], &after[..]].concat();
        self.stage_around(Text::from_units(&before), Text::from_units(&after));
    }

    /// `None` where the text at hand has another length in that case.
    fn in_case(mut self, upper: bool) -> Option<Sought> {
        self.settle();
        let units = in_case(&self.units, upper);
        self.stages.push(Stage::Case { upper });
        (units.len() == self.units.len()).then_some(Sought { units, ..self })
    }

    /// `None` where a search cannot count the stages and no match says what they lead to.
    fn decoded(mut self, plus: bool) -> Option<Sought> {
        self.settle();
        self.stages.push(Stage::Decode { plus });
        // Where the text at hand spells none, nothing of it says where units would be.
        self.units = decode::decoded(self.units, plus).unwrap_or_default();
        self.is_decoded = true;
        (is_counted(&self.stages) || !self.groups.0.is_empty()).then_some(self)
    }

    fn cut(&mut self, cutting: Cutting) {
        self.settle();
        let (start, count) = cutting.of(&self.units);
        self.stages.push(stage(cutting));
        if !is_counted(&self.stages) {
            // It is taken to be counted from the start, as it lies in this text.
            let at_hand = Places::between(Bound::Start(start), Bound::Start(start + count));
            self.stages.pop();
            self.stages.push(stage(Cutting::Places(at_hand)));
            self.holds = Holds::AtHand;
        }
        if self.is_decoded {
            // Which units spell those inside only the decoding knows, so all of them are sought.
            let from = start as usize;
            self.units = self.units[from..from + count as usize].to_vec();
            return;
        }
        // The units of the source that are inside, or the place between two where they would be.
        let (begin, end) = (self.at, self.at + self.run.to - self.run.from);
        let inside = |at: u32| at.clamp(start, start + count).clamp(begin, end);
        let (from, to) = (inside(begin), inside(end));
        self.run = Part {
            from: self.run.from + from - begin,
            to: self.run.from + to - begin,
        };
        self.at = from.saturating_sub(start);
        let from = start as usize;
        self.units = self.units[from..from + count as usize].to_vec();
    }
}

fn stage(cutting: Cutting) -> Stage {
    let count_of = |units: u32| (units != ALL).then_some(units);
    match cutting {
        Cutting::Places(places) => Stage::Cut(Cut {
            skip: places.skip,
            last: count_of(places.last),
            first: count_of(places.first),
            drop: places.drop,
        }),
        Cutting::Split(split) => Stage::Split(Split {
            unit: split.unit,
            from: split.from,
            to: count_of(split.to),
        }),
        Cutting::Group(_) => unreachable!("a group is a step of its own"),
    }
}
