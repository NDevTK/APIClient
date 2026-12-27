//! OpenType 1.9.1: one lookup of GSUB or GPOS over a run: which glyphs it passes over ("lookupFlag bit enumeration"), which it matches, and
//! the lookups that a context has done at the places of its match ("Common structures for contextual lookup subtables").

use super::buffer::{Buffer, Info, is, props};
use super::gdef::Gdef;
use super::layout::{Lookup, Of, class, covered};
use super::{Scale, gpos, gsub};
use crate::table::Bytes;

/// How many glyphs a context may be of, and how many contexts may be done within one another. Those of HarfBuzz.
const LONGEST: usize = 64;
const DEEPEST: usize = 64;

/// How a plan has a lookup done.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Asked {
    pub lookup: u16,
    /// The bits of the features that ask for it: a glyph has one of them, or it is not for that.
    pub mask: u32,
    /// Whether joiners and non-joiners are passed over like others that are ignorable.
    pub passes_non_joiners: bool,
    pub passes_joiners: bool,
    /// Whether all of a match is of one syllable.
    pub in_syllable: bool,
}

/// What a subtable is done with.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Did {
    /// It is about other glyphs.
    Nothing,
    Done,
    /// It is a context, whose lookups come next.
    Opened,
}

/// What a glyph is compared with: a number is that of a glyph, of a class, or the offset of a coverage table.
#[derive(Clone, Copy)]
pub enum Match<'a> {
    Glyph,
    Class(Bytes<'a>),
    Covered(Bytes<'a>),
}

impl Match<'_> {
    fn holds(self, glyph: u16, number: u16) -> bool {
        match self {
            Match::Glyph => glyph == number,
            Match::Class(classes) => class(classes, glyph) == number,
            Match::Covered(table) => table
                .from(number.into())
                .is_some_and(|table| covered(table, glyph).is_some()),
        }
    }
}

/// A row of 16-bit numbers and what they are.
#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub numbers: Bytes<'a>,
    pub count: usize,
    pub of: Match<'a>,
}

impl Row<'_> {
    fn holds(&self, at: usize, glyph: u16) -> bool {
        let number = self.numbers.u16(2 * at);
        number.is_some_and(|number| self.of.holds(glyph, number))
    }
}

/// A context that was matched, while its lookups are done.
struct Open<'a> {
    /// The places of its glyphs, as `Buffer::sides` counts those before, and where it ends.
    places: Vec<usize>,
    end: usize,
    /// "SequenceLookupRecord", so many of them, and which is next.
    records: Bytes<'a>,
    count: usize,
    next: usize,
    /// The place that the last one was done at, and how many glyphs there were.
    runs: Option<(usize, usize)>,
    /// The flags of the lookup that it is of.
    flags: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Skip {
    No,
    Yes,
    /// It is passed over where it does not match.
    Else,
}

pub struct Apply<'a, 'b> {
    pub of: Of,
    pub table: Bytes<'a>,
    pub lookups: &'a [Option<Lookup>],
    pub gdef: &'b Gdef<'a>,
    pub scale: Scale,
    /// Where on its axes the font is taken.
    pub place: &'a [i16],
    pub is_rtl: bool,
    pub buffer: &'b mut Buffer,
    asked: Asked,
    pub flags: u32,
    /// The last glyph that a mark may stand on, looked for up to a place: `gpos`.
    pub base: (Option<usize>, usize),
    /// The places of the glyphs that were matched last.
    pub matched: Vec<usize>,
    open: Vec<Open<'a>>,
    /// Subtables that were tried, and glyphs that were compared.
    pub work: u64,
}

impl<'a, 'b> Apply<'a, 'b> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        of: Of,
        (table, lookups): (Bytes<'a>, &'a [Option<Lookup>]),
        gdef: &'b Gdef<'a>,
        (scale, place): (Scale, &'a [i16]),
        is_rtl: bool,
        buffer: &'b mut Buffer,
        asked: Asked,
    ) -> Apply<'a, 'b> {
        let lookup = lookups.get(usize::from(asked.lookup));
        let flags = lookup.and_then(|lookup| Some(lookup.as_ref()?.flags));
        Apply {
            of,
            table,
            lookups,
            gdef,
            scale,
            place,
            is_rtl,
            buffer,
            asked,
            flags: gdef.flags(flags.unwrap_or(0)),
            base: (None, 0),
            matched: Vec::new(),
            open: Vec::new(),
            work: 0,
        }
    }

    fn lookup(&self, number: u16) -> Option<&'a Lookup> {
        self.lookups.get(usize::from(number))?.as_ref()
    }

    /// Whether the lookup is to be done at a glyph at all.
    pub fn is_for(&self, info: &Info) -> bool {
        info.mask & self.asked.mask != 0 && self.gdef.passes(info, self.flags)
    }

    pub fn mask(&self) -> u32 {
        self.asked.mask
    }

    /// The lookup at the glyph in turn, with all that it has done by others. Whether anything was done; if not, the glyph is in turn still.
    pub fn once(&mut self) -> bool {
        let mut did = self.subtables(self.asked.lookup);
        while let Some(mut open) = self.open.pop() {
            if let Some(ran) = open.runs.take()
                && did
            {
                open.settle(ran, self.buffer.sides().iter().sum());
            }
            match self.next_of(&mut open) {
                Some(number) if self.open.len() + 1 < DEEPEST => {
                    self.open.push(open);
                    did = self.subtables(number);
                }
                Some(_) => {
                    self.open.push(open);
                    did = false;
                }
                None => {
                    self.buffer.go_to(open.end);
                    self.flags = open.flags;
                    did = true;
                }
            }
        }
        did
    }

    /// The next lookup of a context, with its glyph in turn.
    fn next_of(&mut self, open: &mut Open<'a>) -> Option<u16> {
        while open.next < open.count && !self.buffer.is_full {
            let record = open.records.from(4 * open.next)?;
            open.next += 1;
            let (place, number) = (usize::from(record.u16(0)?), record.u16(2)?);
            let all = self.buffer.sides().iter().sum();
            let Some(at) = open.places.get(place).filter(|at| **at < all) else {
                continue;
            };
            self.buffer.go_to(*at);
            open.runs = Some((place, all));
            return Some(number);
        }
        None
    }

    fn subtables(&mut self, number: u16) -> bool {
        let Some(lookup) = self.lookup(number) else {
            return false;
        };
        let around = self.flags;
        self.flags = self.gdef.flags(lookup.flags);
        for at in &lookup.subtables {
            self.work += 1;
            let table = self.table.from(*at).expect("it was read");
            let did = if self.of.contexts().contains(&lookup.kind) {
                self.context(table, lookup.kind == self.of.contexts()[1])
            } else {
                match self.of {
                    Of::Gsub => gsub::apply(self, lookup.kind, table),
                    Of::Gpos => gpos::apply(self, lookup.kind, table),
                }
            };
            match did.unwrap_or(Did::Nothing) {
                Did::Nothing => {}
                Did::Done => {
                    self.flags = around;
                    return true;
                }
                Did::Opened => {
                    self.open.last_mut().expect("it was opened").flags = around;
                    return true;
                }
            }
        }
        self.flags = around;
        false
    }

    /// Whether a lookup is done within a context.
    pub fn is_within(&self) -> bool {
        !self.open.is_empty()
    }

    fn skips(&self, info: &Info, is_beside: bool, flags: u32) -> Skip {
        if !self.gdef.passes(info, flags) {
            return Skip::Yes;
        }
        let is_gpos = self.of == Of::Gpos;
        let non_joiners = is_gpos || is_beside && self.asked.passes_non_joiners;
        let joiners = is_beside || self.asked.passes_joiners;
        let is_ignored = info.is_ignored()
            && (non_joiners || !info.has(is::NON_JOINER))
            && (joiners || !info.has(is::JOINER))
            && (is_gpos || !info.has(is::HIDDEN));
        if is_ignored { Skip::Else } else { Skip::No }
    }

    /// Whether a glyph is the next one of a match, passed over (none), or ends it.
    pub fn meets(
        &self,
        info: &Info,
        is_beside: bool,
        flags: u32,
        holds: Option<&dyn Fn(u16) -> bool>,
    ) -> Option<bool> {
        let skip = self.skips(info, is_beside, flags);
        if skip == Skip::Yes {
            return None;
        }
        let syllable = self.buffer.info.get(self.buffer.at).map(|now| now.syllable);
        let is_other = self.of == Of::Gsub
            && self.asked.in_syllable
            && syllable.is_some_and(|own| own != 0 && own != info.syllable);
        let mask = if is_beside { u32::MAX } else { self.asked.mask };
        let holds = match info.mask & mask != 0 && !is_other {
            false => Some(false),
            true => holds.map(|holds| holds(info.glyph)),
        };
        match (holds, skip) {
            (Some(true), _) | (None, Skip::No) => Some(true),
            (_, Skip::No) => Some(false),
            _ => None,
        }
    }

    /// The next glyph behind a place that is not passed over.
    pub fn after(
        &self,
        at: usize,
        is_beside: bool,
        flags: u32,
        holds: Option<&dyn Fn(u16) -> bool>,
    ) -> Option<usize> {
        for (i, info) in self.buffer.info.iter().enumerate().skip(at + 1) {
            if let Some(is_met) = self.meets(info, is_beside, flags, holds) {
                return is_met.then_some(i);
            }
        }
        None
    }

    /// The same before one, as `Buffer::before` has them.
    pub fn before(
        &self,
        at: usize,
        is_beside: bool,
        flags: u32,
        holds: Option<&dyn Fn(u16) -> bool>,
    ) -> Option<usize> {
        for (i, info) in self.buffer.before()[..at].iter().enumerate().rev() {
            if let Some(is_met) = self.meets(info, is_beside, flags, holds) {
                return is_met.then_some(i);
            }
        }
        None
    }

    /// Matches the glyph in turn and those behind it that the row has. Where the match ends, and how many parts a ligature of them has; the
    /// places are in `matched`.
    pub fn input(&mut self, row: Row<'a>) -> Option<(usize, usize)> {
        let at = self.buffer.at;
        self.matched.clear();
        self.matched.push(at);
        let first = self.buffer.info[at];
        let mut parts = usize::from(first.lig_parts());
        (row.count < LONGEST).then_some(())?;
        let (id, part) = (first.lig_id(), first.lig_part());
        // Whether the ligature that the first stands on is passed over, so that marks of its other parts go with it.
        let mut is_over = None;
        let mut last = at;
        for i in 0..row.count {
            self.work += 1;
            last = self.after(last, false, self.flags, Some(&|glyph| row.holds(i, glyph)))?;
            self.matched.push(last);
            let info = &self.buffer.info[last];
            if id != 0 && part != 0 {
                if (id, part) != (info.lig_id(), info.lig_part()) {
                    let over = *is_over.get_or_insert_with(|| self.passes_ligature(id));
                    over.then_some(())?;
                }
            } else if info.lig_id() != 0 && info.lig_part() != 0 && info.lig_id() != id {
                return None;
            }
            parts += usize::from(info.parts_in_ligature());
        }
        Some((last + 1, parts))
    }

    fn passes_ligature(&self, id: u8) -> bool {
        let own = self.buffer.out.iter().rev();
        let mut own = own.take_while(|info| self.buffer.is_apart && info.lig_id() == id);
        let base = own.find(|info| info.lig_part() == 0);
        base.is_some_and(|base| self.skips(base, false, self.flags) == Skip::Yes)
    }

    /// Matches those before the glyph in turn, the nearest first. Where that begins.
    pub fn backtrack(&mut self, row: Row<'a>) -> Option<usize> {
        let mut at = self.buffer.sides()[0];
        for i in 0..row.count {
            self.work += 1;
            at = self.before(at, true, self.flags, Some(&|glyph| row.holds(i, glyph)))?;
        }
        Some(at)
    }

    /// Matches those from a place on. Where that ends.
    pub fn lookahead(&mut self, end: usize, row: Row<'a>) -> Option<usize> {
        let mut last = end - 1;
        for i in 0..row.count {
            self.work += 1;
            last = self.after(last, true, self.flags, Some(&|glyph| row.holds(i, glyph)))?;
        }
        Some(last + 1)
    }

    /// "Contextual" and "Chained contexts" lookups, by their three formats.
    fn context(&mut self, table: Bytes<'a>, is_chained: bool) -> Option<Did> {
        let glyph = self.buffer.now().glyph;
        match table.u16(0)? {
            format @ (1 | 2) => {
                let own = covered(table.at_u16(2)?, glyph)?;
                let class_at = |at| Match::Class(table.at_u16(at).unwrap_or_default());
                let (of, sets) = match (format, is_chained) {
                    (1, _) => ([Match::Glyph; 3], 4),
                    (_, false) => ([class_at(4); 3], 6),
                    (_, true) => ([class_at(4), class_at(6), class_at(8)], 10),
                };
                let own = match of[1] {
                    Match::Class(classes) => usize::from(class(classes, glyph)),
                    _ => own,
                };
                (own < usize::from(table.u16(sets)?)).then_some(())?;
                let set = table.at_u16(sets + 2 + 2 * own)?;
                for i in 0..usize::from(set.u16(0)?) {
                    let rule = set.at_u16(2 + 2 * i)?;
                    if self.rule(rule, is_chained, of) == Some(true) {
                        return Some(Did::Opened);
                    }
                }
                None
            }
            3 => {
                // What the others have for a rule, but that the first glyph is among those matched.
                let of = Match::Covered(table);
                let counted = |table: Bytes<'a>| Some(usize::from(table.u16(0)?));
                if !is_chained {
                    let (count, records) = (counted(table.from(2)?)?, usize::from(table.u16(4)?));
                    let numbers = table.from(6)?;
                    let input = Row { numbers, count, of };
                    let none = Row { count: 0, ..input };
                    let all = [none, input, none];
                    let rest = numbers.from(2 * count)?;
                    return self.matches(all, true, rest, records).map(Did::of_open);
                }
                let mut all = [Row {
                    numbers: table,
                    count: 0,
                    of,
                }; 3];
                let mut from = table.from(2)?;
                for one in &mut all {
                    let count = counted(from)?;
                    let numbers = from.from(2)?;
                    *one = Row { numbers, count, of };
                    from = numbers.from(2 * count)?;
                }
                let records = counted(from)?;
                self.matches(all, true, from.from(2)?, records)
                    .map(Did::of_open)
            }
            _ => None,
        }
    }

    /// "SequenceRule table" and "ChainedSequenceRule table", whose numbers of the glyphs are without the first one.
    fn rule(&mut self, rule: Bytes<'a>, is_chained: bool, of: [Match<'a>; 3]) -> Option<bool> {
        let counted = |table: Bytes<'a>| Some(usize::from(table.u16(0)?));
        if !is_chained {
            let (count, records) = (counted(rule)?.checked_sub(1)?, usize::from(rule.u16(2)?));
            let numbers = rule.from(4)?;
            let row = |count| Row {
                numbers,
                count,
                of: of[1],
            };
            let all = [row(0), row(count), row(0)];
            return self.matches(all, false, numbers.from(2 * count)?, records);
        }
        let mut from = rule;
        let mut row = |of: Match<'a>, less: usize| {
            let count = counted(from)?.checked_sub(less)?;
            let numbers = from.from(2)?;
            from = numbers.from(2 * count)?;
            Some(Row { numbers, count, of })
        };
        let all = [row(of[0], 0)?, row(of[1], 1)?, row(of[2], 0)?];
        let records = counted(from)?;
        self.matches(all, false, from.from(2)?, records)
    }

    /// Whether the glyphs before, from the one in turn on, and behind them are those of the rows. Then the context is open.
    fn matches(
        &mut self,
        [before, mut input, after]: [Row<'a>; 3],
        has_first: bool,
        records: Bytes<'a>,
        count: usize,
    ) -> Option<bool> {
        if has_first {
            let glyph = self.buffer.now().glyph;
            (input.count > 0 && input.holds(0, glyph)).then_some(())?;
            input = Row {
                numbers: input.numbers.from(2)?,
                count: input.count - 1,
                ..input
            };
        }
        let (match_end, _) = self.input(input)?;
        let end = self.lookahead(match_end, after)?;
        let start = self.backtrack(before)?;
        self.buffer.hold_from(start, end);
        let (own, at) = (self.buffer.sides()[0], self.buffer.at);
        self.open.push(Open {
            places: self.matched.iter().map(|i| i - at + own).collect(),
            end: match_end - at + own,
            records,
            count,
            next: 0,
            runs: None,
            flags: self.flags,
        });
        Some(true)
    }

    /// Has a new glyph be what GDEF says of it, or else what it is thought to be.
    pub fn becomes(&mut self, glyph: u16, done: u16, guess: u16) {
        let gdef = self.gdef;
        self.buffer.digest.add(glyph);
        let info = self.buffer.now();
        let mut own = info.props | props::SUBSTITUTED | done;
        if done & props::LIGATED != 0 {
            own &= !props::MULTIPLIED;
        }
        info.props = match (gdef.props(glyph), guess) {
            (Some(new), _) => own & props::DONE | new,
            (None, 0) => own,
            (None, guess) => own & props::DONE | guess,
        };
    }
}

impl Did {
    fn of_open(is_open: bool) -> Did {
        if is_open { Did::Opened } else { Did::Nothing }
    }
}

impl Open<'_> {
    /// Moves the places behind the one at which a lookup made more glyphs or fewer, as HarfBuzz's apply_lookup does.
    fn settle(&mut self, (ran, before): (usize, usize), now: usize) {
        let mut delta = now as isize - before as isize;
        if delta == 0 {
            return;
        }
        let end = self.end as isize + delta;
        let own = self.places[ran] as isize;
        if end < own {
            delta += own - end;
        }
        self.end = end.max(own) as usize;
        let count = self.places.len();
        let next = ran + 1;
        if delta > 0 {
            let more = delta as usize;
            if more + count > LONGEST {
                // HarfBuzz does none of those behind it.
                self.next = self.count;
                return;
            }
            for place in &mut self.places[next..] {
                *place += more;
            }
            let new = (1..=more).map(|by| own as usize + by);
            self.places.splice(next..next, new);
        } else {
            let fewer = (delta.unsigned_abs()).min(count - next);
            self.places.drain(next..next + fewer);
            for place in &mut self.places[next..] {
                *place = place.saturating_sub(fewer);
            }
        }
    }
}
