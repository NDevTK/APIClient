//! A request of a path made again by the page's own code: from the page's start, with other texts where a person set them, at the present time and
//! with the present cookies and other draws. So what the page computes of these, a signature, a token sent twice or an encoding, is right for
//! them, whatever it is. The path is what the record was made of: its texts, its answers, the replies that it had and what was done to it. It
//! asks nobody anything, and no other path parts from it.
//!
//! Residual. Not covered: a value of JSON that the page computed of what a source holds, as of a decoded text, which is not set by itself; a
//! new reply where the page reads it as it comes, in pieces; storage as it is now; and a request of a socket. The next diff builds: the pieces.
//! Absence shows as: a request composed with a value of the reply that the record had, though the person had a new one.

use crate::act::Act;
use crate::explorer::{Explorer, Here, Waiting};
use crate::fact::Learned;
use crate::network::{Given, Requests};
use crate::record::{Kind, Record};
use crate::shared::Shared;
use crate::sources::Source;
use crate::stand::Stand;
use crate::table::Table;
use crate::trail::Trail;
use crate::way::{Answered, Later, Way};
use renderer_base::{Text, json};
use renderer_js::store::Name;
use renderer_page::source::{STATUS, header, replied_to};
use renderer_page::{Asked, Reply};
use std::rc::Rc;

const COOKIES: &str = "document.cookie";

/// What a person sets for it.
#[derive(Clone, Debug)]
pub struct Input {
    /// The name of a source of the record.
    pub source: String,
    /// The place of a value in it, as [`crate::record::Place::path`] has it, and of what kind the text is there. In the page's cookies it is
    /// the name of one. Without a place the text is all that the source holds.
    pub path: Option<(String, Kind)>,
    pub text: String,
}

/// What a server answers now to the request of another record, whose reply the path had.
#[derive(Clone, Debug)]
pub struct Renewed {
    pub record: u32,
    pub reply: Reply,
}

/// What the zone has now.
#[derive(Clone, Copy, Debug)]
pub struct Present<'a> {
    /// In milliseconds since 1970.
    pub time: f64,
    pub seed: u64,
    /// As `Visit::cookies` has them.
    pub cookies: &'a [&'a str],
}

/// What came of it.
#[derive(Clone, Debug)]
pub enum Composed {
    /// The request, and which of the runs of the record are others now, by their numbers.
    Same {
        record: Box<Record>,
        changed: Vec<u32>,
    },
    /// The path asked for something else there: with another method, or at an address of another shape.
    Other { record: Box<Record> },
    /// It never came there, and answered this question, which was said by now, otherwise than the path of the record did.
    Left { question: Option<u32> },
    /// It never came there though it answered all alike. The record whose reply it waited for, if it did.
    Ended { needs: Option<u32> },
    /// What the record was made of is not here.
    Gone,
}

/// What a record was made of.
pub(crate) struct Recipe {
    texts: Table<Text>,
    /// Whether the page's cookies are those of the visit on it.
    has_cookies: bool,
    answers: Trail<Answered>,
    told: Trail<u32>,
    given: Trail<Given>,
    begins: Requests,
    /// The page's numbers of the requests that had no answer yet when it came there.
    open: Vec<u32>,
    acts: Shared<Act>,
    /// Those of the record's sources that are the text of a reply or its status, with the page's number of the request.
    replies: Vec<(u32, String)>,
    /// The request's number in its page, where the page's code asked for it, and what of its method and address are the page's own.
    id: u32,
    calls: Vec<(u32, u32)>,
    own: String,
    /// A digest of each of its runs.
    runs: Vec<u64>,
    work: u64,
}

/// What a path is there for that makes a request again.
pub(crate) struct Composes {
    number: u32,
    recipe: Rc<Recipe>,
    /// What the person set: the source, and the place in it.
    inputs: Vec<(Name, Option<String>)>,
    /// By the page's number of the request.
    replies: Vec<(u32, Reply)>,
    /// How much later it is now than it was on the path, in milliseconds.
    pub skew: f64,
    answers: Vec<bool>,
    told: Vec<u32>,
    came: Vec<Given>,
}

/// How a path that makes a request again goes on.
#[derive(Clone, Default)]
pub(crate) struct Composing {
    pub of: Option<Rc<Composes>>,
    /// It answered a question otherwise: the number of that, where it is said.
    left: Option<Option<u32>>,
    pub is_over: bool,
}

impl Composing {
    /// The next reply that the path of the record had, if the page asked for that by now.
    pub fn given_next(&self, requests: &Requests) -> Option<Given> {
        let of = self.of.as_ref().filter(|_| self.left.is_none())?;
        let next = of.came.get(requests.count as usize)?;
        requests.has_open(next.id()).then_some(*next)
    }

    /// Whether a person set the value at this place of the source, or what holds it.
    pub fn is_set(&self, source: Name, path: &str) -> bool {
        let mut inputs = self.of.iter().flat_map(|of| &of.inputs);
        inputs.any(|(of, at)| {
            let is_in = |at: &String| {
                path.strip_prefix(&at[..])
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            };
            *of == source && at.as_ref().is_none_or(is_in)
        })
    }

    /// What a server answers now to the page's request of this number.
    pub fn renewed(&self, id: u32) -> Option<&Reply> {
        let mut all = self.of.iter().flat_map(|of| &of.replies);
        all.find(|of| of.0 == id).map(|of| &of.1)
    }

    pub fn has_left(&self) -> bool {
        self.left.is_some()
    }

    /// The place among the requests of all paths of the one that the page asks for as its own of this number.
    pub fn entry(&self, id: u32) -> Option<u32> {
        let of = self.of.as_ref().filter(|_| self.left.is_none())?;
        let given = of.came.iter().find(|given| given.id() == id);
        given.map(Given::entry)
    }
}

/// How a value is spelled in JSON.
pub(crate) fn literal(kind: Kind, text: &str) -> Vec<u16> {
    let units: Vec<u16> = text.encode_utf16().collect();
    match kind {
        Kind::Text => json::quoted(&units),
        _ => units,
    }
}

/// The cookies (RFC 6265 §4.2.1 Syntax) with this value for the one that the place names.
fn with_cookie(cookies: &str, path: &str, value: &str) -> String {
    let name = path.trim_start_matches('/');
    let name = name.replace("~1", "/").replace("~0", "~");
    let is_other = |of: &&str| of.split_once('=').is_none_or(|(of, _)| of != name);
    let others = cookies.split("; ").filter(|of| !of.is_empty());
    let mut all: Vec<&str> = others.filter(is_other).collect();
    let own = format!("{name}={value}");
    all.push(&own);
    all.join("; ")
}

/// The JSON with this value there, and with what has to hold it where nothing does: a value that nobody had is written as nothing.
pub(crate) fn with(json: &[u16], path: &str, value: Vec<u16>) -> Option<Vec<u16>> {
    let (mut path, mut value) = (path, value);
    loop {
        if let Some(with) = json::with(json, path, Some(&value)) {
            return Some(with);
        }
        let (above, name) = path.rsplit_once('/')?;
        let units = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        value = match name {
            "0" => [units("["), value, units("]")].concat(),
            _ => {
                let name = json::quoted(&units(&name.replace("~1", "/").replace("~0", "~")));
                [units("{"), name, units(":"), value, units("}")].concat()
            }
        };
        path = above;
    }
}

fn digests(record: &Record) -> Vec<u64> {
    let one = |run: &crate::record::Run| {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut digest = DefaultHasher::new();
        run.text.hash(&mut digest);
        digest.finish()
    };
    record.runs().into_iter().map(one).collect()
}

impl Explorer<'_> {
    /// Keeps what the record was made of.
    pub(crate) fn keeps_recipe(&mut self, here: &Here, asked: Asked, record: &Record) {
        let way = &here.way;
        let cookies = way.source(self.store.name(COOKIES));
        let recipe = Recipe {
            texts: way.sources.texts().clone(),
            has_cookies: cookies.is_none_or(|of: &Source| of.held == of.visit),
            answers: way.answers().clone(),
            told: way.told().clone(),
            given: way.requests.given.clone(),
            begins: Requests::start(way.requests.page()),
            open: way.requests.open_ones().map(|(id, _)| id).collect(),
            acts: way.acts.clone(),
            replies: (record.sources.iter())
                .filter_map(|of| Some((replied_to(&of.name)?.0, of.name.clone())))
                .collect(),
            id: asked.id,
            calls: self.calls(),
            own: own(record),
            runs: digests(record),
            work: way.work,
        };
        self.recipes.insert(record.number, Rc::new(recipe));
    }

    /// Makes the request of this record again. What comes of it is in [`Explorer::composed`], under the number.
    pub fn compose(
        &mut self,
        number: u32,
        record: u32,
        (inputs, renewed): (&[Input], &[Renewed]),
        present: &Present<'_>,
    ) -> bool {
        let Some(recipe) = self.recipes.get(&record).cloned() else {
            self.composed.push((number, Composed::Gone));
            return false;
        };
        let mut texts = recipe.texts.clone();
        let start = self.first_world();
        self.enter(start);
        self.pages.interpreter.skew = present.time - self.pages.interpreter.start;
        let now = (self.pages).begins_anew(&mut self.world, present.seed, present.cookies);
        let start = self.leave();
        let cookies = self.store.name(COOKIES);
        if recipe.has_cookies && texts.get(cookies.0).is_some() {
            texts.set(cookies.0, Text::from(&now[..]));
        }
        let mut replies = Vec::new();
        for of in renewed {
            let given = recipe.given.iter();
            let is_its = |given: &&Given| self.recorder.record_of(given.entry()) == Some(of.record);
            for given in given.filter(is_its) {
                replies.push((given.id(), of.reply.clone()));
            }
        }
        for (id, name) in &recipe.replies {
            let Some((_, reply)) = replies.iter().find(|of| of.0 == *id) else {
                continue;
            };
            let text = match header(name) {
                _ if name.starts_with(STATUS) => reply.status.to_string(),
                Some((of, _)) => {
                    let all = reply.headers.iter();
                    let all = all.filter(|(name, _)| name.eq_ignore_ascii_case(of));
                    let all: Vec<&str> = all.map(|(_, value)| &value[..]).collect();
                    all.join(", ")
                }
                // Encoding §6 "UTF-8 decode", as a script reads a body.
                None => {
                    let body = reply.body.strip_prefix(b"\xEF\xBB\xBF");
                    String::from_utf8_lossy(body.unwrap_or(&reply.body)).into_owned()
                }
            };
            texts.set(self.store.name(name).0, Text::from(&text[..]));
        }
        for input in inputs {
            let source = self.store.name(&input.source);
            let text = match &input.path {
                None => Some(Text::from(&input.text[..])),
                Some((path, _)) if source == cookies => (texts.get(source.0))
                    .map(|held| Text::from(&with_cookie(&held.to_string(), path, &input.text)[..])),
                Some((path, kind)) => texts.get(source.0).and_then(|held| {
                    let units: Vec<u16> = held.units().collect();
                    let with = with(&units, path, literal(*kind, &input.text))?;
                    Some(Text::from_units(&with))
                }),
            };
            let Some(text) = text.filter(|_| texts.get(source.0).is_some()) else {
                let needs = None;
                self.composed.push((number, Composed::Ended { needs }));
                return false;
            };
            texts.set(source.0, text);
        }
        let turned = |all: &mut dyn Iterator<Item = bool>| {
            let mut all: Vec<bool> = all.collect();
            all.reverse();
            all
        };
        let mut came: Vec<Given> = recipe.given.iter().copied().collect();
        came.reverse();
        let mut told: Vec<u32> = recipe.told.iter().copied().collect();
        told.reverse();
        let composes = Composes {
            number,
            skew: present.time - self.pages.interpreter.start,
            answers: turned(&mut recipe.answers.iter().map(|asked| asked.answer)),
            told,
            came,
            replies,
            recipe: recipe.clone(),
            inputs: inputs
                .iter()
                .map(|of| {
                    let path = of.path.as_ref().map(|(path, _)| path.clone());
                    (self.store.name(&of.source), path)
                })
                .collect(),
        };
        let mut way = Way::default();
        way.later = Later::of(texts);
        way.due = recipe.acts.clone();
        way.requests = recipe.begins.clone();
        way.composing.of = Some(Rc::new(composes));
        self.composes(Stand::at(start, way));
        true
    }

    /// The answer of such a path to its next question: what it was told, where the path of the record was, and else what its own texts say.
    /// `None` where neither says any.
    pub(crate) fn answers_again(
        &mut self,
        here: &mut Here,
        likely: Option<bool>,
        fact: impl Fn(bool) -> Option<Learned>,
    ) -> Option<bool> {
        let of = here.way.composing.of.clone().expect("it is one");
        let number = here.way.questions();
        let had = of.answers.get(number as usize).copied();
        let had = had.filter(|_| !here.way.composing.has_left());
        let is_told = of.told.binary_search(&number).is_ok();
        let answer = match had.filter(|_| is_told || likely.is_none()) {
            Some(had) => had,
            None => likely?,
        };
        here.way = here.way.with(answer, likely, fact(answer));
        // Behind the last question of the record it asks what the page asks on its way to the request.
        if had.is_some_and(|had| had != answer) {
            let question = self.says_questions(&here.way);
            here.way.composing.left = Some(question);
        }
        Some(answer)
    }

    /// Whether the page asks for the request that is made again, which is over then.
    pub(crate) fn comes_to(&mut self, here: &mut Here, asked: Asked) -> bool {
        let of = here.way.composing.of.clone().expect("it is one");
        let is_there = asked.id == of.recipe.id;
        if !(is_there || here.way.composing.has_left()) || self.calls() != of.recipe.calls {
            return false;
        }
        let record = self.states_again(here, asked);
        let is_same = own(&record) == of.recipe.own;
        if !is_there && !is_same {
            return false;
        }
        let runs = digests(&record);
        let record = Box::new(record);
        let composed = match is_same {
            true => {
                let is_other = |at: &usize| runs.get(*at) != of.recipe.runs.get(*at);
                let changed = (0..runs.len()).filter(is_other).map(|at| at as u32);
                Composed::Same {
                    changed: changed.collect(),
                    record,
                }
            }
            false => Composed::Other { record },
        };
        self.composed.push((of.number, composed));
        here.way.composing.is_over = true;
        true
    }

    /// The path goes on no further and did not come there. `waits`: the request that it waits for, by its place among those of all paths.
    pub(crate) fn never_comes(&mut self, here: &Here, waits: Option<u32>) {
        let Some(of) = &here.way.composing.of else {
            return;
        };
        if here.way.composing.is_over {
            return;
        }
        let recipe = &of.recipe;
        // Those that the path of the record did without are no reason.
        let mut open = here.way.requests.open_ones();
        let waits = open.find(|(id, of)| Some(*of) == waits && !recipe.open.contains(id));
        let waits = waits.map(|(_, entry)| entry);
        let composed = match here.way.composing.left {
            Some(question) => Composed::Left { question },
            None => Composed::Ended {
                needs: waits.and_then(|entry| self.recorder.record_of(entry)),
            },
        };
        self.composed.push((of.number, composed));
    }

    /// The path of these that goes on now: before all others, until it did far more than the one of the record. A page may go on for ever, so
    /// from then on every other turn is theirs.
    pub(crate) fn next_composing(&mut self) -> Option<Box<Waiting>> {
        let had = std::mem::take(&mut self.had_composing);
        let next = self.composing.pop_front_if(|of| !had || !is_long(of));
        self.had_composing = next.is_some();
        next
    }

    /// It goes on after its turn, a long one behind the others.
    pub(crate) fn composes_on(&mut self, path: Box<Waiting>) {
        match is_long(&path) {
            true => self.composing.push_back(path),
            false => self.composing.push_front(path),
        }
    }

    /// Nobody waits any more for the request of this number, if it is not made by now. How far it came is told as if the path had ended there.
    pub fn stops_composing(&mut self, number: u32) {
        let numbers = self.composing.iter().map(|path| {
            let of = path.stand.way.composing.of.as_ref();
            of.map(|of| of.number)
        });
        let path = numbers.into_iter().position(|of| of == Some(number));
        let Some(path) = path.and_then(|at| self.composing.remove(at)) else {
            return;
        };
        let composed = match path.stand.way.composing.left {
            Some(question) => Composed::Left { question },
            None => Composed::Ended { needs: None },
        };
        self.composed.push((number, composed));
    }
}

/// Whether it did more than twice the work that the path of the record had, and a little: what a page does by the way.
fn is_long(of: &Waiting) -> bool {
    /// A placeholder, as twice is: no page was measured with it.
    const BESIDE: u64 = 1_000_000;
    let way = &of.stand.way;
    let recipe = way.composing.of.as_ref().map(|of| &of.recipe);
    recipe.is_some_and(|recipe| way.work > 2 * recipe.work + BESIDE)
}

/// The method and the path of the address, but for what is not the page's own there.
pub(crate) fn own(record: &Record) -> String {
    let mut out = String::new();
    for run in record.method.iter().chain(&record.address) {
        match (&run.text, run.from.is_empty()) {
            (Some(text), true) => out += text,
            _ => out += "{}",
        }
        out.push(' ');
    }
    let end = out.find(['?', '#']).unwrap_or(out.len());
    out.truncate(end);
    out
}
