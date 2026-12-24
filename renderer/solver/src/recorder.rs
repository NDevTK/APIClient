//! What is said of the requests that the paths of a page make: `record.rs`'s facts, taken from a path at the moment it asks.

use crate::explorer::{Explorer, Here};
use crate::fact::Fact;
use crate::network::Marks;
use crate::record::{At, Body, Need, Place, Record, Run, Runs, Sighting, Source, What};
use crate::units::{self, Part, Stretch};
use crate::way::Way;
use renderer_base::json;
use renderer_heap::Value;
use renderer_js::assumed::words;
use renderer_js::reads;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_page::Asked;
use renderer_string_domain::{Place as Stands, Test};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// What two requests have in common that are one record: their texts, but for what stands in the place of a source.
#[derive(PartialEq, Eq, Hash)]
struct Shape {
    method: Vec<Bit>,
    address: Vec<Bit>,
    headers: Vec<(String, Vec<Bit>)>,
    body: Option<(String, Vec<Bit>)>,
}

#[derive(PartialEq, Eq, Hash)]
enum Bit {
    Known(Option<String>),
    /// Of which sources, and of which values where they are JSON.
    From(Vec<(Name, Option<String>)>),
}

struct Said {
    /// The number of the record that was said last of it, and how the paths came to be of which one was said.
    number: u32,
    marks: Vec<Marks>,
    /// What the sources of its texts held.
    held: HashSet<Vec<String>>,
}

#[derive(Default)]
pub(crate) struct Recorder {
    said: HashMap<Shape, Said>,
    count: u32,
}

/// The sources that a record names, in the order in which it does.
struct Named<'w> {
    store: &'w Store,
    way: &'w Way,
    names: Vec<Name>,
}

impl Named<'_> {
    fn place(&mut self, of: &Stretch) -> Place {
        let known = self.names.iter().position(|name| *name == of.source);
        let source = known.unwrap_or_else(|| {
            self.names.push(of.source);
            self.names.len() - 1
        });
        Place {
            source: source as u32,
            from: of.units.start,
            to: of.units.end,
            kept: of.kept,
            path: self.pointer(of),
        }
    }

    /// Where the path knows its source to be JSON, the place of the value.
    fn pointer(&self, of: &Stretch) -> Option<String> {
        let source = self.way.source(of.source)?;
        let is_it = |fact: &Fact| fact.test == Test::Json && fact.yes && !fact.given;
        let is_whole = |fact: &Fact| fact.steps[..] == [crate::fact::Step::Of(of.source)];
        let mut facts = source.facts.iter();
        facts.find(|fact| is_it(fact) && is_whole(fact))?;
        let held: Vec<u16> = source.held.units().collect();
        let units = of.units.start as usize..of.units.end as usize;
        Some(json::pointer(&held, units))
    }

    fn runs(&mut self, parts: Vec<Part>) -> Runs {
        let run = |part: Part| Run {
            text: part.text.map(|text| text.to_string()),
            from: part.from.iter().map(|of| self.place(of)).collect(),
        };
        parts.into_iter().map(run).collect()
    }

    fn need(&mut self, fact: &Fact) -> Need {
        let held = |name| self.way.source(name).map(|of| of.held.clone());
        let parts = units::of_steps(&fact.steps, &held);
        Need {
            of: self.runs(parts),
            what: what(self.store, fact),
            yes: fact.yes,
            given: fact.given,
        }
    }

    fn sources(&self) -> Vec<Source> {
        let sources = self.names.iter().map(|name| {
            let of = self.way.source(*name).expect("a path has read its sources");
            Source {
                name: self.store.text(*name).to_string(),
                class: of.class,
                visit: of.visit.to_string(),
                held: of.held.to_string(),
            }
        });
        sources.collect()
    }

    fn held(&self) -> Vec<String> {
        let sources = self.names.iter().filter_map(|name| self.way.source(*name));
        sources.map(|of| of.held.to_string()).collect()
    }

    fn bits(&self, runs: &Runs) -> Vec<Bit> {
        let bit = |run: &Run| match &run.from[..] {
            [] => Bit::Known(run.text.clone()),
            from => {
                let of = |place: &Place| (self.names[place.source as usize], place.path.clone());
                Bit::From(from.iter().map(of).collect())
            }
        };
        runs.iter().map(bit).collect()
    }
}

fn what(store: &Store, fact: &Fact) -> What {
    if let Some(pattern) = fact.pattern {
        if pattern == reads::spells(store) {
            return What::Other("it has a decoding, as decodeURIComponent reads it".to_owned());
        }
        let of = store.pattern(pattern);
        let [source, flags] = [of.source, of.flags].map(|name| store.text(name).to_string());
        return match of.group {
            0 => What::Matches {
                pattern: source,
                flags,
            },
            group => What::Other(format!(
                "a match of /{source}/{flags} has its group {group}"
            )),
        };
    }
    match &fact.test {
        Test::Equal(text) => What::Equals(text.to_string()),
        Test::Holds { text, place } => {
            let text = text.to_string();
            let at = match place {
                Stands::At(0) => At::Start,
                Stands::First {
                    from: 0, most: 0, ..
                } => At::Start,
                Stands::End => At::End,
                Stands::First {
                    from: 0,
                    least: 0,
                    most: u32::MAX,
                } => At::Somewhere,
                Stands::First { least, most, .. } | Stands::Last { least, most, .. } => {
                    let until = match most {
                        &u32::MAX => String::new(),
                        most => format!(" and at {most} at the latest"),
                    };
                    return What::Other(format!("it has {text:?} at {least} or later{until}"));
                }
                Stands::At(at) => return What::Other(format!("it has {text:?} at {at}")),
            };
            What::Has { text, at }
        }
        Test::Length { least, most } => What::Length {
            least: *least,
            most: *most,
        },
        Test::Number { interval, .. } => What::Number {
            least: interval.low,
            most: interval.high,
            with_least: interval.low_in,
            with_most: interval.high_in,
        },
        Test::Json => What::Json,
        Test::Unit { index, .. } => What::Other(format!("its unit at {index} is one of a set")),
        Test::Pattern(_) => unreachable!("a question about a pattern has its number"),
    }
}

/// Whether the page asked for the text that the source holds: a value that it has a use for.
fn is_sought(fact: &Fact) -> bool {
    let asks_for = match &fact.test {
        Test::Equal(_) | Test::Holds { .. } | Test::Number { .. } | Test::Pattern(_) => true,
        Test::Length { .. } | Test::Unit { .. } | Test::Json => false,
    };
    asks_for && fact.yes && !fact.given && fact.number.is_some()
}

impl Explorer<'_> {
    /// Says the request that the path asks for, unless one like it was said: then only the values that are new in it, if the page
    /// asked for them. One is said again of a path that needed less for it. `number` is that of the `Ask`.
    ///
    /// Residual: a script's place in the code is not said. It comes with the interpreter's own knowledge of where a call stands;
    /// until then `Record::at` is none.
    pub(crate) fn record(&mut self, here: &Here, asked: Asked, number: Option<u32>) {
        if here.attack().is_some() {
            // Its texts are markup, and what they lead to was asked for before.
            return;
        }
        let (store, mem, way) = (self.store, &self.world.mem, &here.way);
        let parts = self.pages.parts(&self.world, asked);
        let mut named = Named {
            store,
            way,
            names: Vec::new(),
        };
        let held = |name| way.source(name).map(|of| of.held.clone());
        let mut runs = |v: Value| named.runs(units::parts(store, mem, v, &held));
        let (method, address) = (runs(parts.method), runs(parts.address));
        let headers = parts.headers.into_iter();
        let headers =
            headers.map(|(name, value)| (text::whole(store, mem, name).to_string(), runs(value)));
        let headers: Vec<(String, Runs)> = headers.collect();
        let body = parts.body.map(|body| {
            let kind = headers
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case("content-type"));
            let kind =
                kind.map(|(_, runs)| runs.iter().filter_map(|run| run.text.as_deref()).collect());
            let kind = kind.unwrap_or_default();
            if text::has_parts(store, mem, body) {
                return Body::Text {
                    kind,
                    runs: runs(body),
                };
            }
            // The units of a body are its bytes.
            let bytes: Vec<u8> = text::units(store, mem, body)
                .iter()
                .map(|unit| *unit as u8)
                .collect();
            let length = bytes.len() as u64;
            String::from_utf8(bytes).map_or(Body::Bytes { length }, |text| Body::Text {
                kind,
                runs: vec![Run {
                    text: Some(text),
                    from: Vec::new(),
                }],
            })
        });
        let shape = Shape {
            method: named.bits(&method),
            address: named.bits(&address),
            headers: headers
                .iter()
                .map(|(name, runs)| (name.clone(), named.bits(runs)))
                .collect(),
            body: body.as_ref().map(|body| match body {
                Body::Text { kind, runs } => (kind.clone(), named.bits(runs)),
                Body::Bytes { length } => (length.to_string(), Vec::new()),
                Body::Parts(_) => unreachable!("no body is made of parts yet"),
            }),
        };
        let (marks, held) = (Marks::of(way), named.held());
        let next = self.recorder.count;
        let said = self.recorder.said.entry(shape).or_insert(Said {
            number: next,
            marks: Vec::new(),
            held: HashSet::new(),
        });
        let is_new = said.held.insert(held.clone());
        if said.marks.iter().any(|of| of.are_of(marks)) {
            let mut facts = named.names.iter().filter_map(|name| way.source(*name));
            if is_new && facts.any(|of| of.facts.iter().any(|fact| is_sought(fact))) {
                self.sightings.push(Sighting {
                    record: said.number,
                    held: (0..).zip(held).collect(),
                });
            }
            return;
        }
        said.marks.push(marks);
        said.number = next;
        self.recorder.count += 1;
        // A fact about two sources is in the list of each.
        let mut facts: Vec<&Rc<Fact>> = way.sources.iter().flat_map(|of| of.facts.iter()).collect();
        facts.retain(|fact| fact.number.is_some());
        facts.sort_by_key(|fact| fact.number);
        facts.dedup_by_key(|fact| fact.number);
        let given = facts.iter().filter(|fact| fact.given).count() as u32;
        let needs = facts.into_iter().map(|fact| named.need(fact)).collect();
        self.records.push(Record {
            number: next,
            asked: number,
            sources: named.sources(),
            method,
            address,
            headers,
            body,
            at: None,
            needs,
            unexplained: way.given() - given,
            assumed: words(way.assumed).collect(),
        });
    }
}
