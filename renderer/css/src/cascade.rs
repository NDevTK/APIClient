//! css-cascade-6 §3 Cascading: which declaration each longhand of an element has its value from.
//!
//! Residual. Not covered: the user's own sheets. The next diff builds: a host that has such. Absence shows as: a person's own font size
//! that no page has.

use crate::block::{Block, Declaration, Of};
use crate::keywords::kw;
use crate::properties::{LONGHANDS, Property, longhand};
use crate::rules::{Used, context};
use crate::value::{Item, Value, Values};
use renderer_base::hash::Seeded;
use renderer_content::store::Name;
use std::collections::HashMap;
use url::Base;

/// §3.1 and §3.2: whose sheet it is. What HTML's attributes say of the looks of an element is the author's, before all else of theirs.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub enum Origin {
    /// Of css-transitions-1, whose declarations are all important, and stronger than any other that is.
    Transition,
    #[default]
    Browser,
    Hints,
    Author,
    Animation,
}

/// The layer of the rules in none, behind all others of their origin, and that of the element's own `style`.
pub const NO_LAYER: u16 = u16::MAX - 1;
pub const OWN_STYLE: u16 = u16::MAX;

/// A rule's declarations, or those of the element itself, and where they stand in the cascade. What is given to `cascade` stands in the
/// order of the normal ones, the strongest last.
#[derive(Clone, Copy)]
pub struct Declared<'a> {
    pub origin: Origin,
    /// See `rules::context`.
    pub context: u8,
    pub layer: u16,
    pub values: &'a Values,
    pub declarations: &'a [Declaration],
    pub important: bool,
    /// What the addresses in it are relative to.
    pub base: Option<&'a Base>,
}

impl<'a> Declared<'a> {
    pub fn of_rule(of: &'a Used, rule: u32, (context, layer): (u8, u16)) -> Declared<'a> {
        let Used {
            origin,
            sheet,
            base,
            ..
        } = of;
        let rule = &sheet.rules[rule as usize];
        let own = rule.declarations.start as usize..rule.declarations.end as usize;
        Declared {
            origin: *origin,
            context,
            layer,
            values: &sheet.values,
            declarations: &sheet.declarations[own],
            important: rule.important,
            base: base.as_deref(),
        }
    }

    /// What is passed over where a value of these declarations is so.
    pub fn reverted(&self, value: &[Item]) -> Option<Reverted> {
        match value {
            [Item::Keyword(kw::REVERT)] => Some(Reverted::Origin(self.origin)),
            [Item::Keyword(kw::REVERT_LAYER)] => {
                Some(Reverted::Layer(self.origin, self.context, self.layer))
            }
            [Item::Keyword(kw::REVERT_RULE)] => Some(Reverted::Rule(self.place())),
            _ => None,
        }
    }

    /// Which rule it is, by where its declarations are kept.
    fn place(&self) -> usize {
        self.declarations.as_ptr() as usize
    }

    pub fn of_block(block: &'a Block, origin: Origin, base: Option<&'a Base>) -> Declared<'a> {
        Declared {
            origin,
            context: context::OWN,
            layer: OWN_STYLE,
            values: &block.values,
            declarations: &block.declarations,
            important: block.declarations.iter().any(|d| d.important),
            base,
        }
    }
}

/// What a longhand has.
#[derive(Clone, Copy, Debug)]
pub struct Winner {
    /// The number of its `Declared`.
    pub of: u16,
    pub value: Value,
    /// How many were stronger than it, for two longhands that are one in the end.
    pub strength: u32,
}

/// css-cascade-5 §7.3.4 and §7.3.5, and css-cascade-6 `revert-rule`: whose declarations are passed over from here on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reverted {
    Origin(Origin),
    Layer(Origin, u8, u16),
    /// See `Declared::place`.
    Rule(usize),
}

#[derive(Clone, Copy, Default)]
struct Slot {
    /// The cascade that it is filled in.
    round: u32,
    winner: Option<Winner>,
    reverted: Option<Reverted>,
}

/// A cascade's results, whose memory the next one has.
pub struct Cascade {
    round: u32,
    slots: Vec<Slot>,
    /// The longhands that have a declaration, in no order.
    pub set: Vec<u16>,
    /// The custom properties that have one, likewise.
    pub custom: Vec<(Name, Winner)>,
    customs: HashMap<Name, (Option<u32>, Option<Reverted>), Seeded>,
}

impl Default for Cascade {
    fn default() -> Cascade {
        Cascade {
            round: 0,
            slots: vec![Slot::default(); LONGHANDS.len()],
            set: Vec::new(),
            custom: Vec::new(),
            customs: HashMap::default(),
        }
    }
}

impl Cascade {
    pub fn winner(&self, longhand: u16) -> Option<Winner> {
        let slot = &self.slots[usize::from(longhand)];
        slot.winner.filter(|_| slot.round == self.round)
    }

    pub fn custom_winner(&self, name: Name) -> Option<Winner> {
        let at = self.customs.get(&name)?.0?;
        Some(self.custom[at as usize].1)
    }

    pub fn has_custom(&self, name: Name) -> bool {
        self.customs.get(&name).is_some_and(|own| own.0.is_some())
    }

    /// Gives a longhand the value of another one, or none.
    pub fn put(&mut self, longhand: u16, winner: Option<Winner>) {
        let round = self.round;
        let slot = &mut self.slots[usize::from(longhand)];
        let had = slot.round == round && slot.winner.is_some();
        if !had && winner.is_some() {
            self.set.push(longhand);
        }
        *slot = Slot {
            round,
            winner,
            reverted: None,
        };
    }

    /// The next one for a longhand or a custom property whose winner turned out to be reverted.
    pub fn below(
        &self,
        all: &[Declared<'_>],
        what: Of,
        winner: Winner,
        reverted: Reverted,
    ) -> Option<Winner> {
        let mut reverted = reverted;
        for at in (0..usize::from(winner.of)).rev() {
            let of = &all[at];
            if is_passed(reverted, of) {
                continue;
            }
            let is = |declaration: &&Declaration| match (declaration.of, what) {
                (Of::Property(own), Of::Property(_)) if own.longhand().is_some() => {
                    declaration.of == what
                }
                (Of::Property(all), Of::Property(own)) => all.longhands().contains(&own.0),
                _ => declaration.of == what,
            };
            let mut plain = of.declarations.iter().rev().filter(|d| !d.important);
            let Some(declaration) = plain.find(is) else {
                continue;
            };
            let value = declaration.value;
            match of.reverted(of.values.get(value)) {
                Some(again) => reverted = again,
                None => {
                    return Some(Winner {
                        of: at as u16,
                        value,
                        strength: winner.strength,
                    });
                }
            }
        }
        None
    }

    /// Finds them. The declarations are taken from the strongest on, so the first of each longhand stays.
    pub fn run(&mut self, all: &[Declared<'_>]) {
        self.round += 1;
        self.set.clear();
        self.custom.clear();
        self.customs.clear();
        let mut strength = 0;
        // §3.1: important ones go the other way round by their origins, by their contexts and by their layers in each.
        if all.iter().any(|of| of.important) {
            let mut order: Vec<usize> = (0..all.len()).filter(|at| all[*at].important).collect();
            let own = |of: &Declared<'_>| of.layer == OWN_STYLE;
            order.sort_by_key(|at| {
                let of = &all[*at];
                let behind = std::cmp::Reverse(*at);
                (of.origin, of.context, !own(of), of.layer, behind)
            });
            for at in order {
                self.take(all, at, true, &mut strength);
            }
        }
        for at in (0..all.len()).rev() {
            self.take(all, at, false, &mut strength);
        }
    }

    fn take(&mut self, all: &[Declared<'_>], at: usize, important: bool, strength: &mut u32) {
        let of = &all[at];
        for declaration in of.declarations.iter().rev() {
            if declaration.important != important {
                continue;
            }
            *strength += 1;
            let value = declaration.value;
            let winner = Winner {
                of: at as u16,
                value,
                strength: *strength,
            };
            let reverted = of.reverted(of.values.get(value));
            match declaration.of {
                Of::Property(property) if property.longhand().is_some() => {
                    self.offer(property.0, of, winner, reverted);
                }
                Of::Property(all) => {
                    for longhand in all.longhands() {
                        self.offer(longhand, of, winner, reverted);
                    }
                }
                Of::Custom(name) => {
                    let (has, before) = self.customs.entry(name).or_default();
                    if has.is_some() || before.is_some_and(|before| is_passed(before, of)) {
                        continue;
                    }
                    if reverted.is_some() {
                        *before = reverted;
                    } else {
                        *has = Some(self.custom.len() as u32);
                        self.custom.push((name, winner));
                    }
                }
            }
        }
    }

    fn offer(
        &mut self,
        longhand: u16,
        of: &Declared<'_>,
        winner: Winner,
        reverted: Option<Reverted>,
    ) {
        let slot = &mut self.slots[usize::from(longhand)];
        if slot.round != self.round {
            *slot = Slot {
                round: self.round,
                winner: None,
                reverted: None,
            };
        }
        if slot.winner.is_some() || slot.reverted.is_some_and(|before| is_passed(before, of)) {
            return;
        }
        if reverted.is_some() {
            slot.reverted = reverted;
        } else {
            slot.winner = Some(winner);
            self.set.push(longhand);
        }
    }
}

/// Whether the declarations are among those that were reverted.
fn is_passed(reverted: Reverted, of: &Declared<'_>) -> bool {
    let author = |origin: Origin| origin.max(Origin::Hints);
    match reverted {
        Reverted::Origin(Origin::Browser) => true,
        Reverted::Origin(origin) => author(of.origin) >= author(origin),
        Reverted::Layer(origin, context, layer) => {
            (of.origin, of.context, of.layer) == (origin, context, layer)
        }
        Reverted::Rule(place) => of.place() == place,
    }
}

/// css-logical-1 §4: the physical longhand that a flow-relative one is, for a box that is written so: `vertical` lines, lines and blocks
/// that go to the left, text that goes from the right.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Flow {
    pub vertical: bool,
    /// Lines follow one another from the right to the left.
    pub leftward: bool,
    /// The inline direction goes up or to the left.
    pub backward: bool,
}

/// The names of the flow-relative longhands, each with `*` where the side, the axis or the corner stands, and of the physical ones.
const LOGICAL: &[(&str, &str)] = &[
    ("margin-*", "margin-*"),
    ("padding-*", "padding-*"),
    ("inset-*", "*"),
    ("border-*-width", "border-*-width"),
    ("border-*-style", "border-*-style"),
    ("border-*-color", "border-*-color"),
    ("scroll-margin-*", "scroll-margin-*"),
    ("scroll-padding-*", "scroll-padding-*"),
];
const AXES: &[(&str, &str)] = &[
    ("*-size", "*"),
    ("min-*-size", "min-*"),
    ("max-*-size", "max-*"),
    ("contain-intrinsic-*-size", "contain-intrinsic-*"),
];
const DIRECTIONS: &[(&str, &str)] = &[
    ("overflow-*", "overflow-*"),
    ("overscroll-behavior-*", "overscroll-behavior-*"),
];
const CORNERS: &[(&str, &str)] = &[
    ("border-*-radius", "border-*-radius"),
    ("corner-*-shape", "corner-*-shape"),
];

/// The pairs of a flow-relative longhand and its physical one for each flow, by the number of the flow.
pub fn logical(flow: Flow) -> &'static [(u16, u16)] {
    static ALL: std::sync::OnceLock<Vec<Vec<(u16, u16)>>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| (0..8).map(pairs).collect());
    &all[usize::from(flow.vertical)
        | usize::from(flow.leftward) << 1
        | usize::from(flow.backward) << 2]
}

fn pairs(flow: usize) -> Vec<(u16, u16)> {
    let (vertical, leftward, backward) = (flow & 1 != 0, flow & 2 != 0, flow & 4 != 0);
    let turned = |pair: [&'static str; 2], turned: bool| match turned {
        true => [pair[1], pair[0]],
        false => pair,
    };
    let (block, inline) = match vertical {
        true => (turned(["left", "right"], leftward), ["top", "bottom"]),
        false => (["top", "bottom"], ["left", "right"]),
    };
    let inline = turned(inline, backward);
    let mut pairs = Vec::new();
    let mut put = |names: &[(&str, &str)], logical: &str, physical: &str| {
        for (from, to) in names {
            let from = longhand(&from.replace('*', logical));
            pairs.push((from, longhand(&to.replace('*', physical))));
        }
    };
    for (i, edge) in ["start", "end"].iter().enumerate() {
        put(LOGICAL, &format!("block-{edge}"), block[i]);
        put(LOGICAL, &format!("inline-{edge}"), inline[i]);
        for (j, other) in ["start", "end"].iter().enumerate() {
            let sides = [block[i], inline[j]];
            // A corner has the vertical side first.
            let [side, end] = turned(sides, matches!(sides[0], "left" | "right"));
            put(
                CORNERS,
                &format!("{edge}-{other}"),
                &format!("{side}-{end}"),
            );
        }
    }
    let across = |vertical: bool, names: [&'static str; 2]| names[usize::from(vertical)];
    put(AXES, "inline", across(vertical, ["width", "height"]));
    put(AXES, "block", across(!vertical, ["width", "height"]));
    put(DIRECTIONS, "inline", across(vertical, ["x", "y"]));
    put(DIRECTIONS, "block", across(!vertical, ["x", "y"]));
    pairs
}

/// Whether a longhand is a flow-relative one.
pub fn is_logical(longhand: u16) -> bool {
    static ALL: std::sync::OnceLock<Vec<bool>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| {
        let mut all = vec![false; LONGHANDS.len()];
        for (logical, _) in logical(Flow::default()) {
            all[usize::from(*logical)] = true;
        }
        all
    });
    all[usize::from(longhand)]
}

/// The name of a longhand, for messages.
pub fn name(longhand: u16) -> &'static str {
    Property(longhand).name()
}
