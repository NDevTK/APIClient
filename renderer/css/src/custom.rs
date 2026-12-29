//! css-variables-1 §2.2 Resolving Dependency Cycles and §3 Using Cascading Variables: the custom properties of an element, each put
//! together once those are that it names. No page decides how deep this program goes: what waits for another one is on a stack.

use crate::block::Of;
use crate::cascade::{Cascade, Declared, Winner};
use crate::compute::Context;
use crate::keywords::{Keyword, kw};
use crate::style::Style;
use crate::styles::{Registry, variable};
use crate::value::Item;
use crate::variables::{Cut, Known, Own, Put, Putting, Sources, wide};
use renderer_base::Text;
use renderer_base::hash::Seeded;
use renderer_content::store::{Name, Store};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// What the custom properties of an element are found from.
pub struct Customs<'a> {
    pub store: &'a Store,
    pub all: &'a [Declared<'a>],
    pub cascade: &'a Cascade,
    /// The style of the element around.
    pub parent: &'a Style,
    pub registered: &'a Registry,
    pub attribute: &'a dyn Fn(Name) -> Option<Text>,
    /// What registered ones are computed by. The size of the font and the height of its lines may be known later only.
    pub context: &'a Context<'a>,
    pub is_known: [bool; 2],
    /// Those that are in a cycle with the font.
    pub in_cycle: &'a HashSet<Name, Seeded>,
    /// One that is not inherited was told to be.
    pub takes: &'a Cell<bool>,
}

/// One that is being put together.
struct Open {
    name: Name,
    winner: Winner,
    putting: Putting,
    /// The lowest place on the stack of what it asks for, by itself or by others. It is in a cycle where that is no higher than its own.
    low: usize,
    /// A length in it is one of the font.
    waits: bool,
}

impl Open {
    fn new(name: Name, winner: Winner) -> Open {
        Open {
            name,
            winner,
            putting: Putting::default(),
            low: usize::MAX,
            waits: false,
        }
    }
}

/// What one comes to.
enum Comes {
    To(Option<Arc<Text>>),
    /// §2: it is inherited, but for one that is registered so.
    Unset,
    /// What it had was reverted.
    Again(Winner),
}

impl Customs<'_> {
    /// Those that have a value of their own, and those that wait for the font. `cut` cuts a text into pieces.
    pub fn found(
        &self,
        cut: &mut dyn FnMut(&Text) -> Option<Arc<Cut>>,
    ) -> (Own, HashSet<Name, Seeded>) {
        let (mut own, mut unset): (Own, _) =
            (HashMap::default(), HashSet::<Name, Seeded>::default());
        let mut waits: HashSet<Name, Seeded> = HashSet::default();
        // Those that others wait for, the one that is put together at the end, and the place of each.
        let mut path: Vec<Open> = Vec::new();
        let mut places: HashMap<Name, usize, Seeded> = HashMap::default();
        for (name, winner) in &self.cascade.custom {
            if own.contains_key(name) {
                continue;
            }
            places.insert(*name, 0);
            path.push(Open::new(*name, *winner));
            while let Some(open) = path.last_mut() {
                let at = places[&open.name];
                let of = &self.all[open.winner.of as usize];
                let comes = match *of.values.get(open.winner.value) {
                    [Item::Keyword(word)] => self.worded(open, word),
                    [Item::Tokens(text)] => {
                        let text = &of.values.texts[text as usize];
                        let value = match cut(text) {
                            None => Some(text.clone()),
                            Some(cut) => {
                                let (is_waiting, low) = (Cell::new(false), open.low);
                                let from = Sources {
                                    variable: &|name| {
                                        is_waiting.set(is_waiting.get() || waits.contains(&name));
                                        match (own.get(&name), places.get(&name)) {
                                            (Some(value), _) => Known::Value(value.clone()),
                                            // This one is known to be in a cycle with it, and goes on without.
                                            (None, Some(place)) if low <= *place => {
                                                Known::Value(None)
                                            }
                                            (None, _) if self.cascade.has_custom(name) => {
                                                Known::Waits
                                            }
                                            (None, _) => Known::Value(self.unset(name)),
                                        }
                                    },
                                    attribute: self.attribute,
                                };
                                let is_in_cycle = low <= at;
                                let put =
                                    cut.step(self.store, &from, &mut open.putting, is_in_cycle);
                                open.waits |= is_waiting.get();
                                match put {
                                    Put::Done(value) => value.filter(|_| open.low > at),
                                    Put::Asks(other) => {
                                        match places.get(&other) {
                                            Some(place) => open.low = open.low.min(*place),
                                            None => {
                                                let winner = self.cascade.custom_winner(other);
                                                let winner = winner.expect("it has a declaration");
                                                places.insert(other, path.len());
                                                path.push(Open::new(other, winner));
                                            }
                                        }
                                        continue;
                                    }
                                }
                            }
                        };
                        match value.as_ref().and_then(wide) {
                            Some(word) => self.worded(open, word),
                            None => self.settled(open, value),
                        }
                    }
                    _ => unreachable!("a custom property has tokens or a keyword"),
                };
                let (name, low) = (open.name, open.low);
                let value = match comes {
                    Comes::Again(winner) => {
                        (open.winner, open.putting) = (winner, Putting::default());
                        continue;
                    }
                    Comes::To(value) => value,
                    Comes::Unset => {
                        unset.insert(name);
                        self.unset(name)
                    }
                };
                if open.waits {
                    waits.insert(name);
                }
                own.insert(name, value);
                places.remove(&name);
                path.pop();
                if let Some(around) = path.last_mut()
                    && low < at
                {
                    around.low = around.low.min(low);
                }
            }
        }
        own.retain(|name, _| !unset.contains(name));
        (own, waits)
    }

    /// What one has without a declaration.
    fn unset(&self, name: Name) -> Option<Arc<Text>> {
        match self.registered.get(&name) {
            Some(of) if !of.inherits => of.initial.clone(),
            of => {
                let around = self.parent.variables.get(name).cloned();
                around.or_else(|| of?.initial.clone())
            }
        }
    }

    /// css-cascade-5 §7.3: that of a CSS-wide keyword.
    fn worded(&self, open: &Open, word: Keyword) -> Comes {
        let parent = self.parent;
        match word {
            kw::INITIAL => {
                let of = self.registered.get(&open.name);
                Comes::To(of.and_then(|of| of.initial.clone()))
            }
            kw::INHERIT => {
                let of = self.registered.get(&open.name);
                let is_told = of.is_some_and(|of| !of.inherits);
                self.takes.set(self.takes.get() || is_told);
                let (variables, alone) = (&parent.variables, &parent.alone);
                Comes::To(variable(self.registered, variables, alone, open.name))
            }
            word => {
                let of = &self.all[open.winner.of as usize];
                let reverted = of.reverted(&[Item::Keyword(word)]);
                let below = reverted.and_then(|reverted| {
                    let what = Of::Custom(open.name);
                    self.cascade.below(self.all, what, open.winner, reverted)
                });
                below.map_or(Comes::Unset, Comes::Again)
            }
        }
    }

    /// That of a text, or of one that is invalid, as css-properties-values-api-1 §2.4 has it for a registered one.
    fn settled(&self, open: &mut Open, text: Option<Text>) -> Comes {
        let text = text.filter(|_| !self.in_cycle.contains(&open.name));
        let Some(of) = self.registered.get(&open.name) else {
            return Comes::To(text.map(Arc::new));
        };
        let computed = text.and_then(|text| {
            let asks = of.syntax.asks_font(self.store, self.context, &text);
            open.waits |= asks[0] && !self.is_known[0] || asks[1] && !self.is_known[1];
            of.syntax.computed(self.store, self.context, &text)
        });
        match computed {
            Some(text) => Comes::To(Some(Arc::new(text))),
            None => Comes::To(self.unset(open.name)),
        }
    }
}
