//! Attacks: what an attacker's text is to become where the page uses it, and what counts as one that works.
//!
//! At a use the parser says where the attacker's units stand, a program is written that leaves that place and runs, and a text
//! of the source is sought that brings it there with every answer the path took. Then the page runs with that text, and only
//! the program itself says that it ran.

use crate::act::{self, Act};
use crate::breakout::breakouts;
use crate::explorer::{Aim, Explorer, Here, Put};
use crate::fact::{Fact, Learned, Step, steps};
use crate::program;
use crate::queue::{Rank, To};
use crate::record::{self, Record};
use crate::sources::Source;
use crate::step::{self, ATTACKER};
use crate::trail::Trail;
use crate::units;
use crate::way::{Unforced, Way};
use renderer_base::{Text, decode};
use renderer_content::source::Entry;
use renderer_heap::Value;
use renderer_js::origin::{Bound, Cutting};
use renderer_js::store::Name;
use renderer_js::unknown;
use renderer_js::{interpret, text};
use renderer_page::source::{Class, OPENER, is_item};
use renderer_page::{Behind, Flags, Gives, Reads, Sent};
use renderer_string_domain::Place;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// What a path is to do that an attack's text leads.
pub(crate) struct Attack {
    /// What its program calls `alert` with, which a person sees on the page that is attacked.
    pub number: i32,
    /// The program's markup, as the source spells it.
    pub payload: Text,
    /// The use it is of.
    of: Rc<Use>,
    /// Which of the texts for that place it is.
    turn: usize,
    /// Whether one of them before was given up without a proof that no text brings it there.
    is_open: bool,
    /// No text brings it there with every answer that the path took, and it is to come there with none of them asked for: which of them the page needs
    /// on the way only the page shows.
    is_alone: bool,
    /// It fired already with so many steps, and is to with fewer: see `shorter`.
    pub shorter: Option<usize>,
    /// Its signs stand as they are where they were escapes, and whether this run is to see that it fires so, with as many steps.
    pub is_plain: bool,
    pub is_respelled: bool,
    pub rank: Rank,
}

impl Attack {
    /// The same program at the same place, on a path that has fewer steps.
    pub(crate) fn again(&self, shorter: usize) -> Attack {
        Attack {
            number: self.number,
            payload: self.payload.clone(),
            of: self.of.clone(),
            turn: self.turn,
            is_open: self.is_open,
            is_alone: self.is_alone,
            shorter: Some(shorter),
            is_plain: self.is_plain,
            is_respelled: false,
            rank: self.rank.clone(),
        }
    }

    pub fn count_acts(&self) -> usize {
        self.of.way.count_acts()
    }

    /// Lets the worlds go that are kept for it.
    pub fn let_go(&self) {
        self.of.way.let_go();
    }

    /// This one having run nothing, the same without what the path was asked, and then the next text for the place. `proven`: no text of the page's
    /// sources brings it there with the answers of the path.
    pub fn next(self, proven: bool) -> Attack {
        let is_open = self.is_open || !proven && !self.is_alone;
        let (turn, is_alone) = match self.is_alone {
            true => (self.turn + 1, false),
            false => (self.turn, true),
        };
        Attack {
            turn,
            is_open,
            is_alone,
            ..self
        }
    }
}

/// A text with an attacker's units where the page uses it.
struct Use {
    sink: Sink,
    site: Rc<Site>,
    /// The path that came there, and what makes the text.
    way: Rc<Way>,
    steps: Rc<[Step]>,
    /// The unit where the first of the attacker's stands.
    at: u32,
}

/// Where a text becomes a program.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sink {
    /// Those that give it to a parser as markup, and of the first the scripts run too.
    DocumentWrite,
    InnerHtml,
    OuterHtml,
    InsertAdjacentHtml,
    SetHtmlUnsafe,
    ContextualFragment,
    Srcdoc,
    /// What `location` and its methods are given: HTML §7.4.2.3.2 The javascript: URL special case.
    Location,
    /// The address of a link that is followed.
    Link,
    /// The address that a form is sent to.
    Form,
    /// The address of a frame.
    Frame,
    /// The address that a script of the page asks for something: what comes from there is the attacker's.
    Request,
    /// The address that a script is loaded from.
    Script,
    /// The text that a script element holds.
    ScriptText,
    /// What is given to `eval`.
    Eval,
    /// The parameters and the body of `Function` and its like.
    Function,
    /// The text that a timer runs.
    Timer,
    /// An attribute that listens.
    Handler,
}

impl Sink {
    /// In the words of the page.
    pub fn name(self) -> &'static str {
        match self {
            Sink::DocumentWrite => "document.write",
            Sink::InnerHtml => "innerHTML",
            Sink::OuterHtml => "outerHTML",
            Sink::InsertAdjacentHtml => "insertAdjacentHTML",
            Sink::SetHtmlUnsafe => "setHTMLUnsafe",
            Sink::ContextualFragment => "createContextualFragment",
            Sink::Srcdoc => "iframe.srcdoc",
            Sink::Location => "location",
            Sink::Link => "a.href",
            Sink::Form => "form.action",
            Sink::Frame => "iframe.src",
            Sink::Request => "the address of a request",
            Sink::Script => "script.src",
            Sink::ScriptText => "script.text",
            Sink::Eval => "eval",
            Sink::Function => "Function",
            Sink::Timer => "setTimeout",
            Sink::Handler => "an attribute that listens",
        }
    }
}

/// Where the first of the attacker's units stands.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Stands {
    /// In markup: where the parser is when it comes to them.
    Markup(Behind),
    /// In an address, behind this.
    Address(String),
    /// In a program, where these fit.
    Program(Vec<usize>),
}

/// How a sink uses its text.
enum Takes<'a> {
    Markup(Reads),
    Address,
    Program(&'a Entry),
}

/// What an address holds that brings a program, the likeliest first: one that runs itself where the page goes there, and one of the
/// attacker's own server where the page loads a script from it.
///
/// Residual: an address that leads the page to another site with no program is said as no more than the request that it is. The diff that
/// states an open redirect seeks the attacker's address at a navigation too.
fn addresses(sink: Sink, before: &str, program: &str) -> Vec<String> {
    // URL §4.4: what stands before an address and is no more than U+0020 is dropped.
    let begins = before.trim_matches(|c| c <= ' ');
    if !matches!(sink, Sink::Script | Sink::Request) {
        // The second passes a filter that looks for the scheme as it is written: the parser drops what is no letter in it.
        let schemes = ["javascript:", "\u{1}jAva\tscript:"];
        let schemes = schemes.iter().filter(|_| begins.is_empty());
        return schemes.map(|of| format!("{of}{program}//")).collect();
    }
    let behind = match begins {
        "" => vec!["https://", "//"],
        "http:" | "https:" => vec!["//"],
        "/" => vec!["/"],
        "//" | "http://" | "https://" => vec![""],
        // A host goes on until something ends it: then what stood there is a part of the attacker's, or a name of who logs in.
        begins => match begins.split_once("//") {
            Some(("" | "http:" | "https:", host)) if !host.contains(['/', '?', '#', '\\']) => {
                vec![".", "@"]
            }
            _ => Vec::new(),
        },
    };
    let address = behind.into_iter().map(|of| format!("{of}{ATTACKER}/"));
    address.collect()
}

/// Which use of a text it is. One that differs in any of this is another, and may be found beside it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct Site {
    /// The places in the page's code of the call and of its callers, the innermost first and each once: a function that calls
    /// itself is one caller however deep it is.
    calls: Vec<(u32, u32)>,
    place: Stands,
    /// How the text is made of its sources, without its known texts, which only say where the parser stands, and without its
    /// cuts: a loop over the parts of an address uses each in one way, whether another part stands behind it or not. Each step is there once, for a
    /// loop that adds to what an element holds has as many as it went round.
    steps: Vec<Step>,
}

/// Which request of the page it is, whatever its address.
#[derive(PartialEq, Eq, Hash)]
struct SentFrom {
    method: String,
    /// What the attacker sets for it.
    names: Vec<String>,
    calls: Vec<(u32, u32)>,
}

/// What is stated of a sink: it, the texts that the sources hold, and the number of steps.
type Stated = (Sink, Vec<(String, String)>, usize);

/// The uses that were attacked. Of a site where a program ran no other is tried, and paths that differ in nothing an attack
/// could meet come to it once.
#[derive(Default)]
pub(crate) struct Sites {
    /// What this loses: of two cuts of one source at one call with the same callers, and of two texts that the same sources make there in another
    /// order, the first that fires is stated alone.
    /// With how many steps each fired at the least.
    fired: HashMap<Rc<Site>, usize>,
    /// The requests to the attacker's server that were stated.
    sent: HashSet<SentFrom>,
    /// Those that bring nothing: the method, the source that the address is read from, and where in that it begins.
    aimed: HashSet<(String, (String, u32))>,
    /// Those that a path came to with nothing in what the attacker sets.
    filled: HashSet<Rc<Site>>,
    /// The texts for a place, by their numbers, that were sought there without what a path was asked. Another path to the place has other answers alone.
    /// One that was given an answer may lack more than that attack may set, so it stands for no other.
    alone: HashSet<(Rc<Site>, usize, bool)>,
    /// The address of an attacker's script is the same at each place that loads it, and one attack.
    stated: HashSet<Stated>,
    /// Those where no program was found to run and nothing proves that none does, with the sink of each.
    open: HashMap<Rc<Site>, Sink>,
    /// The questions that the sources were asked on each path that came with these digests of them.
    tried: HashMap<Tried, Vec<Vec<Asked>>>,
}

type Asked = Trail<Rc<Fact>>;

/// What an attack can meet on a path: the digests of what its sources were asked, and whether one was given an answer.
#[derive(PartialEq, Eq, Hash)]
struct Tried {
    site: Rc<Site>,
    /// Those of the text, with their numbers.
    steps: Vec<Step>,
    asked: Vec<(Name, u64)>,
    given: bool,
}

impl Sites {
    /// Whether no path came to the site with the same questions and answers. Two sets of questions with one digest are told
    /// apart by the questions.
    fn is_new(&mut self, tried: Tried, asked: Vec<Asked>) -> bool {
        let same = |a: &Asked, b: &Asked| {
            a.iter().count() == b.iter().count()
                && a.iter()
                    .zip(b.iter())
                    .all(|(a, b)| Rc::ptr_eq(a, b) || a.is_same(b))
        };
        let known = self.tried.entry(tried).or_default();
        let is_new = !known
            .iter()
            .any(|known| known.iter().zip(&asked).all(|(a, b)| same(a, b)));
        if is_new {
            known.push(asked);
        }
        is_new
    }
}

/// An attack that ran its program on a page whose every step was its own.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Finding {
    pub sink: Sink,
    /// What the attacker sets: each source by its name and the text it holds.
    pub set: Vec<(String, String)>,
    /// How that is done.
    pub steps: Vec<step::Step>,
    /// What a script asks the attacker's server for, where that is all that is found.
    pub request: Option<Sent>,
    /// Whether one of them is an address that the server was not asked for, which may answer another document there.
    pub not_asked: bool,
    /// What a sandbox forbids the document that it ran in.
    pub sandbox: Flags,
}

/// The address of the page with the parts that the sources hold.
fn opened(address: &str, set: &[(String, String)]) -> String {
    let (rest, hash) = address.split_at(address.find('#').unwrap_or(address.len()));
    let (rest, query) = rest.split_at(rest.find('?').unwrap_or(rest.len()));
    let host = rest.find("://").map_or(0, |at| at + 3);
    let (origin, path) = rest.split_at(rest[host..].find('/').map_or(rest.len(), |at| host + at));
    let of = |name: &str, otherwise: &str| {
        let of = set.iter().find(|(source, _)| source == name);
        of.map_or(otherwise.to_owned(), |(_, text)| text.clone())
    };
    let (query, hash) = (of("location.search", query), of("location.hash", hash));
    let path = of("location.pathname", path);
    format!("{origin}{path}{query}{hash}")
}

impl Explorer<'_> {
    /// A script gives the parser `text` by this member.
    pub(crate) fn write(&mut self, here: &Here, by: Gives, parser: Reads, text: Value) {
        let sink = match by {
            Gives::Write => Sink::DocumentWrite,
            Gives::Inner => Sink::InnerHtml,
            Gives::Outer => Sink::OuterHtml,
            Gives::Adjacent => Sink::InsertAdjacentHtml,
            Gives::Unsafe => Sink::SetHtmlUnsafe,
            Gives::Contextual => Sink::ContextualFragment,
            Gives::Srcdoc => Sink::Srcdoc,
        };
        self.reach(here, sink, text, &Takes::Markup(parser));
    }

    /// The page goes to the address `text` by the member.
    pub(crate) fn goes(&mut self, here: &Here, member: Name, text: Value) {
        let named = |name| member == self.store.name(name);
        let sink = match () {
            () if named("href") => Sink::Link,
            () if named("action") => Sink::Form,
            () if named("src") => Sink::Frame,
            () if named("script") => Sink::Script,
            () => Sink::Location,
        };
        self.reach(here, sink, text, &Takes::Address);
    }

    /// The page asks for a script at the address `text`.
    pub(crate) fn loads(&mut self, here: &Here, text: Value) {
        self.reach(here, Sink::Script, text, &Takes::Address);
    }

    /// A script asks for what is at the address `text`. A path goes on with each address of the attacker's server that fits there.
    pub(crate) fn sends(&mut self, here: &Here, text: Value) {
        self.reach(here, Sink::Request, text, &Takes::Address);
    }

    /// The page makes a program of the text `given`.
    pub(crate) fn compiles(&mut self, here: &Here, entry: &Entry, text: &Text, given: Value) {
        if !text::has_parts(self.store, &self.world.mem, given) {
            return;
        }
        let sink = match entry {
            Entry::Script | Entry::Module => Sink::ScriptText,
            Entry::Valued => Sink::Location,
            // A timer calls it from no code.
            Entry::Eval(_) if self.calls().is_empty() => Sink::Timer,
            Entry::Eval(_) => Sink::Eval,
            Entry::Function { .. } => {
                let mut head = text
                    .units()
                    .skip(1)
                    .take_while(|unit| *unit != u16::from(b'('));
                let head = String::from_utf16_lossy(&head.by_ref().collect::<Vec<_>>());
                match head.ends_with(" anonymous") {
                    true => Sink::Function,
                    false => Sink::Handler,
                }
            }
        };
        self.reach(here, sink, given, &Takes::Program(entry));
    }

    /// A text comes to where one may bring a program. An attack on it is sought by itself; the page goes on as it would.
    fn reach(&mut self, here: &Here, sink: Sink, text: Value, takes: &Takes<'_>) {
        // Where another text is not the visit's, or something is done that nobody can do, no attack is a finding.
        //
        // Residual: what such a path would run is not said. The diff that states what a sink's attack rested on seeks it too.
        let is_done = here.way.acts.iter().all(Act::is_done);
        if here.attack().is_some() || here.way.others().next().is_some() || !is_done {
            return;
        }
        let (steps, held) = steps(self.store, &self.world.mem, text);
        let mut way = here.way.clone();
        held.iter().for_each(|held| way.know(held));
        let sources = steps.iter().filter_map(|step| match step {
            Step::Of(name) => way.source(*name),
            _ => None,
        });
        let set: Vec<&Source> = sources.filter(|of| of.class.is_attackers()).collect();
        if set.is_empty() {
            return;
        }
        // Those that the page reads: of a value in JSON, what holds that.
        let read = set.iter().flat_map(|of| {
            let within = of.within.iter().flat_map(|held| held.sources());
            within.filter_map(|name| way.source(name)).chain([*of])
        });
        let read: Vec<(Name, u64)> = read.map(|of| (of.name, of.digest)).collect();
        // The first units that are an attacker's.
        let held = |name| way.source(name).map(|of| of.held.clone());
        let mut first = None;
        let mut end = 0;
        for part in units::of_steps(&steps, &held) {
            let at = end;
            end += part.text.map_or(0, |text| text.len() as u32);
            if part
                .from
                .iter()
                .any(|of| set.iter().any(|source| source.name == of.source))
            {
                first = Some([at, end]);
                break;
            }
        }
        let Some([at, end]) = first else {
            return;
        };
        let (place, calls) = match takes {
            Takes::Markup(parser) => {
                let (place, calls) = self.stands(*parser, text, at);
                (Stands::Markup(place), calls)
            }
            Takes::Program(entry) => {
                let whole = text::whole(self.store, &self.world.mem, text);
                let places = program::places(self.store, &whole, entry, [at, end]);
                (Stands::Program(places), self.calls())
            }
            Takes::Address => {
                let units = text::units(self.store, &self.world.mem, text);
                let before = String::from_utf16_lossy(&units[..at as usize]);
                (Stands::Address(before), self.calls())
            }
        };
        let mut known = HashSet::new();
        let site = Rc::new(Site {
            calls,
            place,
            steps: steps
                .iter()
                .filter(|step| !is_cut(step))
                .map(|step| match step {
                    // Which of the messages it is says nothing of what the page does with it.
                    Step::Of(name) => Step::Of(act::of_any(self.store, *name)),
                    step => without_text(step),
                })
                .filter(|step| known.insert(step.clone()))
                .collect(),
        });
        let tried = Tried {
            site: site.clone(),
            steps: steps.iter().map(without_text).collect(),
            asked: read,
            given: here.way.given() > 0,
        };
        let asked = set.iter().map(|of| of.facts.clone()).collect();
        if self.sites.fired.contains_key(&site) || !self.sites.is_new(tried, asked) {
            return;
        }
        let way = Rc::new(way);
        if let (Sink::Request, Stands::Address(before)) = (sink, &site.place) {
            for address in addresses(sink, before, "") {
                self.leads(&way, steps.clone(), &address, at);
            }
            return;
        }
        if at == end && self.sites.filled.insert(site.clone()) {
            self.leads(&way, steps.clone(), "1", at);
        }
        self.attacks += 1;
        let arm = self.queue.arm(To::Site(site.clone()));
        let rank = Rank::of([arm].into(), &way);
        self.seek_attack(Attack {
            number: self.attacks,
            payload: Text::from(""),
            of: Rc::new(Use {
                sink,
                site,
                way,
                steps,
                at,
            }),
            turn: 0,
            is_open: false,
            is_alone: false,
            shorter: None,
            is_plain: false,
            is_respelled: false,
            rank,
        });
    }

    /// Another path goes on with this text there. Where what the attacker sets is empty, no unit of it says what the page does with it from
    /// here on, such as the code of a listener or the address of a link.
    fn leads(&mut self, way: &Rc<Way>, steps: Rc<[Step]>, text: &str, at: u32) {
        let fact = Fact::holding(Text::from(text), Place::At(at), steps);
        let sought = Rc::new(way.seeking(fact.clone()));
        let aim = Aim::fill(way);
        self.seek(way, &sought, Some(&Learned::Text(fact)), aim);
    }

    /// Where the parser stands once it has read the text that a script writes up to this unit, and the calls that write it.
    fn stands(&mut self, parser: Reads, text: Value, at: u32) -> (Behind, Vec<(u32, u32)>) {
        let other = self.world.fork();
        let mine = self.world.switch(other);
        let [from, to] = [0, at].map(Bound::Start);
        let before = text::cut_at(self.store, &mut self.world.mem, text, from, to);
        let place = self.pages.place_behind(&mut self.world, parser, before);
        let calls = self.calls();
        drop(self.world.switch(mine));
        (place, calls)
    }

    pub(crate) fn calls(&self) -> Vec<(u32, u32)> {
        let mut seen = HashSet::new();
        let calls = interpret::calls(&self.world.mem, &self.world.stack);
        calls.filter(|call| seen.insert(*call)).collect()
    }

    /// The sinks that a text of an attacker's reaches and where no program was found, though nothing proves that there is none.
    pub(crate) fn open_sinks(&self) -> impl Iterator<Item = &'static str> {
        let open = self.sites.open.iter();
        let open = open.filter(|(site, _)| !self.sites.fired.contains_key(*site));
        open.map(|(_, sink)| sink.name())
    }

    /// Whether another attack on the same use ran its program by now.
    pub(crate) fn is_moot(&self, attack: &Attack) -> bool {
        match &attack.shorter {
            None => self.sites.fired.contains_key(&attack.of.site),
            Some(than) => self.sites.fired.get(&attack.of.site) != Some(than),
        }
    }

    /// Seeks a text of the source that brings the attack's to its place.
    pub(crate) fn seek_attack(&mut self, attack: Attack) {
        let of = attack.of.clone();
        if self.is_moot(&attack) {
            return;
        }
        let program = format!("alert({})", attack.number);
        let exact = |text: String| (Text::from(&text[..]), Place::At(of.at));
        let behind = |from| Place::First {
            from,
            least: 0,
            most: u32::MAX,
        };
        let shots: Vec<(Text, Place)> = match &of.site.place {
            Stands::Address(before) => {
                let texts = addresses(of.sink, before, &program).into_iter();
                texts.map(exact).collect()
            }
            Stands::Program(places) => {
                let texts = places.iter().map(|at| program::text(*at, &program));
                // Behind what the attacker's own text has to begin with: an address is a label and a comment.
                let line = Text::from(&format!("\n{program}//")[..]);
                texts.map(exact).chain([(line, behind(of.at))]).collect()
            }
            Stands::Markup(place) => {
                let runs = matches!(of.sink, Sink::DocumentWrite | Sink::Srcdoc);
                let texts = breakouts(self.store, *place, &program, runs).into_iter();
                texts.map(|text| (text, behind(0))).collect()
            }
        };
        let Some((payload, place)) = shots.into_iter().nth(attack.turn) else {
            if attack.is_open {
                self.sites.open.insert(of.site.clone(), of.sink);
            }
            return;
        };
        let fact = Fact::holding(payload.clone(), place, of.steps.clone());
        let payload = spelled(&payload, &of.steps);
        let sought = Rc::new(of.way.seeking(fact.clone()));
        if !attack.is_alone {
            let aim = Aim::attack(Attack { payload, ..attack });
            return self.seek(&of.way, &sought, Some(&Learned::Text(fact)), aim);
        }
        // What the path was asked of these units goes, and nothing else: all other texts, the sender of a message and what the person does stay.
        let source = self.sources_of(&of.way, &fact).pop();
        let source = source.filter(|name| self.is_attackers(&of.way, *name));
        let is_new = (self.sites.alone).insert((of.site.clone(), attack.turn, of.way.given() > 0));
        let put = source.filter(|_| is_new);
        let put = put.map(|source| Put::Part(source, fact));
        let aim = Aim::attack(Attack { payload, ..attack });
        let item = self.puts_in(put, of.way.clone(), sought, aim);
        self.puts(item);
    }

    /// `None` where a text of the path is none that an attacker sets, or nothing was set at all.
    pub(crate) fn finding(&self, path: &Unforced<'_>, sink: Sink) -> Option<Finding> {
        let of = path.attack().filter(|of| !of.is_empty())?;
        let (set, steps) = self.brought_about(path, &of);
        Some(Finding {
            sink,
            request: None,
            sandbox: self.pages.sandbox(&self.world),
            not_asked: of.iter().any(|of| of.class == Class::Address),
            set,
            steps,
        })
    }

    /// The texts that an attacker sets these sources to, each by its source's name, and all that is done for the path.
    pub(crate) fn brought_about(
        &self,
        path: &Unforced<'_>,
        of: &[&Source],
    ) -> (Vec<(String, String)>, Vec<step::Step>) {
        let named = |of: &&Source| (self.store.text(of.name).to_string(), of.held.to_string());
        let set: Vec<(String, String)> = of.iter().map(named).collect();
        let held = |name: &str| {
            let of = set.iter().find(|(source, _)| source == name);
            of.map(|(_, text)| text.clone())
        };
        let mut steps: Vec<step::Step> = path.served().to_vec();
        steps.extend(path.replies(self.store));
        steps.push(step::Step::Open {
            address: opened(&self.address, &set),
            name: held("window.name"),
            referrer: held("document.referrer"),
            is_opener: held(OPENER).is_some_and(|of| !of.is_empty()),
        });
        steps.extend(path.acts(self.store));
        (set, steps)
    }

    /// The path has a script ask the attacker's server for something.
    ///
    /// It is a finding where it brings what the page alone has: something of its storage or its cookies, or a header that authorizes. Else it is a request
    /// that an attacker aims, as any other that they have a part in.
    pub(crate) fn asks_attackers(&mut self, here: &Here, asked: renderer_page::Asked, sent: &Sent) {
        let finding = here.way.unforced();
        let Some(finding) = finding.and_then(|path| self.finding(&path, Sink::Request)) else {
            return;
        };
        let record = self.states_again(here, asked);
        if !brings_own(&record) {
            // The page's own scheme may be before what the attacker aims it with, or theirs: that is one request.
            let is_theirs = |run: &&record::Run| !run.from.is_empty();
            let aimed = record.address.iter().find(is_theirs);
            let aimed = aimed.map(|run| (run.from[0].source, run.from[0].from));
            let aimed =
                aimed.map(|(source, from)| (record.sources[source as usize].name.clone(), from));
            if aimed.is_some_and(|aimed| self.sites.aimed.insert((sent.method.clone(), aimed))) {
                self.record(here, asked, None);
                self.attacked(here, asked, sent.clone());
            }
            return;
        }
        let names = finding.set.iter().map(|(name, _)| name.clone()).collect();
        let site = SentFrom {
            method: sent.method.clone(),
            names,
            calls: self.calls(),
        };
        if self.sites.sent.insert(site) {
            let request = Some(sent.clone());
            self.findings.push(Finding { request, ..finding });
        }
    }

    /// The program of an attack ran. Whether the path ends with that: it goes on, and the next text is tried behind it, where
    /// what it did is nothing that a visit does.
    pub(crate) fn fired(&mut self, here: &Here, value: Value) -> bool {
        let mem = &self.world.mem;
        let said = unknown::example(mem, value).filter(|v| text::is_text(*v));
        let said = said.map(|v| text::whole(self.store, mem, v).to_string());
        let number = said.and_then(|said| said.parse::<i32>().ok());
        let Some(attack) = here.attack().filter(|attack| Some(attack.number) == number) else {
            return false;
        };
        let finding = here.way.unforced();
        let finding = finding.and_then(|path| self.finding(&path, attack.of.sink));
        if self.is_moot(attack) {
            return true;
        }
        if let Some(finding) = finding {
            let count = finding.steps.len();
            let is_no_better = |than| count > than || count == than && !attack.is_respelled;
            if attack.shorter.is_some_and(is_no_better) {
                return true;
            }
            self.sites.fired.insert(attack.of.site.clone(), count);
            if (self.sites.stated).insert((attack.of.sink, finding.set.clone(), count)) {
                self.findings.push(finding);
            }
            self.tries_shorter(here, |rank| {
                Aim::attack(Attack {
                    rank,
                    ..attack.again(count)
                })
            });
            self.tries_plain(here, attack, count);
            return true;
        }
        false
    }
}

/// The payload in the text of a source that the page decodes. What the page parts, tests or refuses the text by before that is not known of a sign, so
/// each is there by its escapes, and so is a letter that the page parts the text at. The decoding gives it back whatever it is.
fn spelled(payload: &Text, steps: &[Step]) -> Text {
    if !steps.iter().any(|step| matches!(step, Step::Decode { .. })) {
        return payload.clone();
    }
    with_plain(payload.units(), steps, "")
}

/// The signs that every part of an address may have.
const SIGNS: &str = "()/.=:,;!*-_";

/// A text that these steps are to make, as the part of an address that they are taken from has it. `None` for one that no address spells.
pub(crate) fn in_address(text: &Text, steps: &[Step]) -> Option<Text> {
    if !steps.iter().any(|step| matches!(step, Step::Decode { .. })) {
        return Some(text.clone());
    }
    let is_whole = char::decode_utf16(text.units()).all(|c| c.is_ok());
    is_whole.then(|| with_plain(text.units(), steps, &format!("{SIGNS}{{}}[]")))
}

/// The same with these signs as they are, but for those that the page parts the text at.
fn with_plain(payload: impl Iterator<Item = u16>, steps: &[Step], signs: &str) -> Text {
    let parts_at = |c: char| {
        let mut splits = steps.iter().filter_map(|step| match step {
            Step::Cut(Cutting::Split(split)) => Some(split.unit),
            _ => None,
        });
        splits.any(|unit| u32::from(unit) == u32::from(c))
    };
    let characters = char::decode_utf16(payload).map(|c| c.expect("a program's markup"));
    let spelled = characters.map(|c| match c {
        c if (c.is_ascii_alphanumeric() || signs.contains(c)) && !parts_at(c) => c.to_string(),
        c => decode::escapes(c).to_string(),
    });
    Text::from(&spelled.collect::<String>()[..])
}

impl Attack {
    /// The same as a person reads it, which fired with so many steps: the signs that every part of an address may have stand as they are. `None` where they
    /// do already.
    pub fn plain(&self, count: usize) -> Option<Attack> {
        let steps = &self.of.steps;
        let is_escaped = steps.iter().any(|step| matches!(step, Step::Decode { .. }));
        let own = is_escaped
            .then(|| decode::decoded(self.payload.units(), false))
            .flatten()?;
        let plain = with_plain(own.into_iter(), steps, SIGNS);
        (!self.is_plain && plain != self.payload).then(|| Attack {
            payload: plain,
            is_plain: true,
            is_respelled: true,
            ..self.again(count)
        })
    }
}

/// Whether the request holds something that only the page has.
fn brings_own(record: &Record) -> bool {
    let authorizes = |name: &str| name.eq_ignore_ascii_case("authorization");
    let is_own = |of: &record::Place| {
        let name = &record.sources[of.source as usize].name;
        name == "document.cookie" || is_item(name)
    };
    let mut headers = record.headers.iter();
    let mut runs = record.runs().into_iter();
    headers.any(|(name, _)| authorizes(name)) || runs.any(|run| run.from.iter().any(is_own))
}

fn without_text(step: &Step) -> Step {
    match step {
        Step::Known(_) => Step::Known(Text::from("")),
        Step::Made(_) => Step::Made(Text::from("")),
        step => step.clone(),
    }
}

fn is_cut(step: &Step) -> bool {
    matches!(step, Step::Cut(_) | Step::Group(_))
}
