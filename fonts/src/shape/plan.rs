//! Which lookups a run has done, in which order and for which of its glyphs, by its script and the features that are asked for: "Features"
//! of OpenType 1.9.1, in the stages that HarfBuzz's hb-ot-map.cc has them.

use super::Feature;
use super::apply::Asked;
use super::layout::{Features, Of, features, name, of_feature};
use super::scripts::{Shaper, tags};
use crate::table::{Bytes, Tables};
use unicode::character::Script;

/// How a feature is asked for.
pub mod wants {
    /// For all glyphs.
    pub const ALL: u8 = 1;
    /// Something is done for it where the font does not have it.
    pub const IS_HELPED: u8 = 2;
    /// Its lookups do not pass over non-joiners, or joiners.
    pub const NON_JOINERS: u8 = 4;
    pub const JOINERS: u8 = 8;
    pub const IN_SYLLABLE: u8 = 16;
}

/// The bit of every feature that is on for all glyphs.
const GLOBAL: u32 = 1 << 31;

struct Wanted {
    tag: [u8; 4],
    how: u8,
    most: u32,
    default: u32,
    /// Behind how many pauses of GSUB it comes.
    stage: usize,
}

pub struct Builder<'a> {
    tables: [Bytes<'a>; 2],
    of: [Features; 2],
    wanted: Vec<Wanted>,
    stage: usize,
}

impl Builder<'_> {
    /// Asks for a feature with a value: for all glyphs or for those that have its bits.
    pub fn add(&mut self, tag: [u8; 4], how: u8, value: u32) {
        self.wanted.push(Wanted {
            tag,
            how,
            most: value,
            default: if how & wants::ALL != 0 { value } else { 0 },
            stage: self.stage,
        });
    }

    pub fn all(&mut self, tags: &[&[u8; 4]], how: u8) {
        for tag in tags {
            self.add(**tag, how | wants::ALL, 1);
        }
    }

    /// The lookups of what is asked for from here on come behind all of those before.
    pub fn pause(&mut self) {
        self.stage += 1;
    }

    pub fn has(&self, tag: &[u8; 4]) -> bool {
        let mut own = self.of.iter().flat_map(|of| &of.own);
        own.any(|own| own.0 == *tag)
    }
}

/// A feature that a plan has bits for.
#[derive(Debug)]
struct Planned {
    tag: [u8; 4],
    mask: u32,
}

#[derive(Debug)]
pub struct Plan {
    pub script: Shaper,
    planned: Vec<Planned>,
    /// The bits that each glyph begins with.
    pub global: u32,
    /// The lookups of GSUB, stage by stage, and those of GPOS.
    pub gsub: Vec<Asked>,
    pub gpos: Vec<Asked>,
    /// Whether GSUB is for this script.
    pub has_script: bool,
    /// Whether the font has places for marks, and whether pairs are of the table `kern`.
    pub has_marks: bool,
    pub is_old: bool,
    /// The bits of the feature `kern`.
    pub kerns: u32,
    /// Whether GPOS is there and for this script.
    pub has_gpos: bool,
}

const COMMON: [&[u8; 4]; 7] = [
    b"abvm", b"blwm", b"ccmp", b"locl", b"mark", b"mkmk", b"rlig",
];
const HORIZONTAL: [&[u8; 4]; 7] = [
    b"calt", b"clig", b"curs", b"dist", b"kern", b"liga", b"rclt",
];

impl Plan {
    /// `own`: the features that a style asks for, of which those for a part of the run have only their values here.
    pub fn new(
        tables: &Tables,
        place: &[i16],
        script: Script,
        is_rtl: bool,
        own: &[(Feature, bool)],
    ) -> Plan {
        let both = Of::BOTH.map(|of| tables.get(of.tag()));
        let tags = tags(script);
        let mut builder = Builder {
            of: both.map(|table| features(table, &tags)),
            tables: both,
            wanted: Vec::new(),
            stage: 0,
        };
        let found = builder.of[0].script;
        let script = Shaper::of(script, found);
        builder.all(&[b"rvrn"], 0);
        builder.pause();
        if is_rtl {
            builder.all(&[b"rtla"], 0);
            builder.add(*b"rtlm", 0, 1);
        } else {
            builder.all(&[b"ltra", b"ltrm"], 0);
        }
        for tag in [b"frac", b"numr", b"dnom"] {
            builder.add(*tag, 0, 1);
        }
        script.wants(&mut builder);
        for tag in COMMON.into_iter().chain(HORIZONTAL) {
            let how = match tag {
                b"mark" | b"mkmk" => wants::NON_JOINERS | wants::JOINERS,
                b"kern" => wants::IS_HELPED,
                _ => 0,
            };
            builder.all(&[tag], how);
        }
        for (feature, is_whole) in own {
            let how = if *is_whole { wants::ALL } else { 0 };
            builder.add(feature.tag, how, feature.value);
        }
        script.wants_not(&mut builder);
        builder.build(script, place, tags.contains(&found.unwrap_or_default()))
    }

    /// The bits of a feature, none where it is not on for anything.
    pub fn mask(&self, tag: &[u8; 4]) -> u32 {
        let own = self.planned.iter().find(|own| own.tag == *tag);
        own.map_or(0, |own| own.mask)
    }

    /// The bits of a feature with this value.
    pub fn with(&self, tag: &[u8; 4], value: u32) -> u32 {
        let mask = self.mask(tag);
        value << mask.trailing_zeros().min(31) & mask
    }
}

impl Builder<'_> {
    fn build(mut self, script: Shaper, place: &[i16], has_script: bool) -> Plan {
        // Of a tag the later ones say more, but it comes where the first one does.
        self.wanted.sort_by_key(|wanted| wanted.tag);
        let mut wanted: Vec<Wanted> = Vec::new();
        for new in std::mem::take(&mut self.wanted) {
            match wanted.last_mut().filter(|last| last.tag == new.tag) {
                None => wanted.push(new),
                Some(last) => {
                    if new.how & wants::ALL != 0 {
                        last.how |= wants::ALL;
                        (last.most, last.default) = (new.most, new.default);
                    } else {
                        last.how &= !wants::ALL;
                        last.most = last.most.max(new.most);
                    }
                    last.how |= new.how & wants::IS_HELPED;
                    last.stage = last.stage.min(new.stage);
                }
            }
        }
        let number = |of: &Features, tag| of.own.iter().find(|own| own.0 == tag).map(|own| own.1);
        let (mut planned, mut global, mut next) = (Vec::new(), GLOBAL, 0);
        let mut lookups = [Vec::new(), Vec::new()];
        let mut required = [0; 2];
        for wanted in &wanted {
            let is_global = wanted.how & wants::ALL != 0 && wanted.most == 1;
            let bits = match is_global {
                true => 0,
                false => (32 - wanted.most.leading_zeros()).min(8),
            };
            if wanted.most == 0 || next + bits >= 31 {
                continue;
            }
            let numbers = [0, 1].map(|of: usize| number(&self.of[of], wanted.tag));
            let needed = self.of[0].required;
            if needed.and_then(|at| name(self.tables[0], at)) == Some(wanted.tag) {
                required = [wanted.stage, 0];
            }
            if numbers == [None; 2] && wanted.how & wants::IS_HELPED == 0 {
                continue;
            }
            let mask = match is_global {
                true => GLOBAL,
                false => ((1 << bits) - 1) << next,
            };
            if !is_global {
                global |= wanted.default << next & mask;
                next += bits;
            }
            planned.push(Planned {
                tag: wanted.tag,
                mask,
            });
            for (of, number) in numbers.into_iter().enumerate() {
                let Some(number) = number else {
                    continue;
                };
                let stage = if of == 0 { wanted.stage } else { 0 };
                for lookup in of_feature(self.tables[of], number, place) {
                    let asked = Asked {
                        lookup,
                        mask,
                        passes_non_joiners: wanted.how & wants::NON_JOINERS == 0,
                        passes_joiners: wanted.how & wants::JOINERS == 0,
                        in_syllable: wanted.how & wants::IN_SYLLABLE != 0,
                    };
                    lookups[of].push((stage, asked));
                }
            }
        }
        for (of, stage) in required.into_iter().enumerate() {
            let Some(number) = self.of[of].required else {
                continue;
            };
            for lookup in of_feature(self.tables[of], number, place) {
                let asked = Asked {
                    lookup,
                    mask: GLOBAL,
                    passes_non_joiners: true,
                    passes_joiners: true,
                    in_syllable: false,
                };
                lookups[of].push((stage, asked));
            }
        }
        // In a stage they come in the order of the font, each once for all features that ask for it.
        let [gsub, gpos] = lookups.map(|mut all| {
            all.sort_by_key(|(stage, asked)| (*stage, asked.lookup));
            all.dedup_by(|(next_stage, next), (stage, asked)| {
                let is_same = (*next_stage, next.lookup) == (*stage, asked.lookup);
                if is_same {
                    asked.mask |= next.mask;
                    asked.passes_non_joiners &= next.passes_non_joiners;
                    asked.passes_joiners &= next.passes_joiners;
                }
                is_same
            });
            all.into_iter().map(|(_, asked)| asked).collect::<Vec<_>>()
        });
        let has = |of: usize, tag: &[u8; 4]| number(&self.of[of], *tag).is_some();
        let is_wanted = script
            .gpos()
            .is_none_or(|tag| self.of[1].script == Some(tag));
        let has_gpos = is_wanted && !self.tables[1].is_empty();
        let mut plan = Plan {
            script,
            planned,
            global,
            gsub,
            gpos: if has_gpos { gpos } else { Vec::new() },
            has_script,
            has_marks: has(1, b"mark"),
            is_old: !(has_gpos && has(1, b"kern")) && script.is_helped(),
            has_gpos,
            kerns: 0,
        };
        plan.kerns = plan.mask(b"kern");
        plan
    }
}
