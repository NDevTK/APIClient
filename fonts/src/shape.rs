//! The glyphs of a text and their places: OpenType 1.9.1 "OpenType Layout", in the order of HarfBuzz's hb-ot-shape.cc, which is what
//! Chrome 159 shapes with. It is a function of the font and of the run alone.
//!
//! A run is shaped by steps, since a page decides how long one is: between two glyphs of a lookup it may rest.
//!
//! Residual. Not covered: vertical text; the tables `morx` and `kerx`; and a rest in the passes that go once over the run before and behind
//! the lookups. The next diffs build: the vertical metrics with vertical lines; and those passes as states. Absence shows as: Japanese text
//! that no line has upright, and a run of a million characters whose first step is long.

mod apply;
mod arabic;
mod buffer;
mod gdef;
mod gpos;
mod gsub;
mod hangul;
mod hebrew;
mod kern;
mod layout;
mod marks;
mod normal;
mod plan;
mod scripts;
mod thai;

use crate::{Face, characters, strikes};
use apply::Apply;
use buffer::{Buffer, Info, Position, is, props};
use gdef::Gdef;
use layout::{Lookup, Of};
use plan::Plan;
use scripts::Shaper;
pub use scripts::is_from_right;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
pub use unicode::character::Script;
use unicode::character::{Category, mirrored};

/// A text of one face, size, direction, script and language.
#[derive(Clone, Debug)]
pub struct Run<'a> {
    /// With what stands around the run, which its shape may go by.
    pub text: &'a [u16],
    pub range: Range<usize>,
    /// In pixels.
    pub size: f32,
    /// Whether advances are whole pixels.
    pub rounds: bool,
    pub script: Script,
    pub is_rtl: bool,
    pub features: &'a [Feature],
}

/// css-fonts-4 §6: a feature of the font and its value for some of the text.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Feature {
    pub tag: [u8; 4],
    pub value: u32,
    pub range: Range<usize>,
}

#[derive(Clone, Default, Debug)]
pub struct Shaped {
    /// In the order in which they are drawn, from the left.
    pub glyphs: Vec<Placed>,
    /// Lookups that were tried and glyphs that were looked at, by which the work is charged.
    pub work: u64,
}

/// A glyph, in pixels from the one before it, y growing downwards.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placed {
    /// 0 where the font has none for the text.
    pub glyph: u16,
    /// The first unit of the text that it is of.
    pub cluster: u32,
    pub advance: [f32; 2],
    pub offset: [f32; 2],
    /// A run may be cut before it without another shape on either side.
    pub is_safe_to_break: bool,
}

/// What a face keeps for its runs: both tables' lookups, and the plans that were asked for.
#[derive(Clone, Default, Debug)]
pub struct Shapes {
    lookups: Arc<OnceLock<[Lookups; 2]>>,
    plans: Arc<Mutex<Plans>>,
}

/// Those of `GSUB` or of `GPOS` by their numbers, without the ones that do not hold together.
type Lookups = Box<[Option<Lookup>]>;
type Plans = HashMap<(Script, bool, Vec<(Feature, bool)>), Arc<Plan>>;

impl Shapes {
    /// Those of the same font at another place, where a feature may have other lookups.
    pub fn elsewhere(&self) -> Shapes {
        Shapes {
            lookups: self.lookups.clone(),
            plans: Arc::default(),
        }
    }
}

/// From font units to 1/65536 of a pixel.
#[derive(Clone, Copy, Debug)]
pub struct Scale {
    size: i32,
    whole: i64,
    part: f32,
}

impl Scale {
    fn new(size: f32, units: u16) -> Scale {
        let size = (size * 65536.0) as i32;
        Scale {
            size,
            whole: (i64::from(size) << 16) / i64::from(units),
            part: size as f32 / f32::from(units),
        }
    }

    fn whole(self, units: i32) -> i32 {
        let own = (i64::from(units) * self.whole + (1 << 15)) >> 16;
        own.clamp(i32::MIN.into(), i32::MAX.into()) as i32
    }

    fn part(self, units: f32) -> f32 {
        units * self.part
    }
}

/// The font at the size of a run.
struct Font<'a> {
    face: &'a Face,
    size: f32,
    /// The characters before the run, the last one first, and those behind it.
    around: [Vec<u32>; 2],
    /// Whether it has places for marks.
    has_marks: bool,
}

impl Font<'_> {
    fn glyph(&self, c: u32) -> Option<u16> {
        self.face.glyph(char::from_u32(c)?)
    }

    /// The glyph of a character with a variation selector behind it: OpenType 1.9.1 cmap, format 14.
    fn selected(&self, c: u32, selector: u32) -> Option<u16> {
        let cmap = self.face.tables.get(b"cmap");
        match characters::selected(cmap, c, selector)? {
            characters::Selected::Other(glyph) => Some(glyph),
            characters::Selected::Same => self.glyph(c),
        }
    }

    /// How far a glyph takes the text, in 1/65536 of a pixel.
    fn advance(&self, glyph: u16) -> i32 {
        let (face, size) = (self.face, self.size);
        let own = match face.has_pictures {
            true => strikes::advance(&face.tables, face.units_per_em, glyph, size),
            false => None,
        };
        match own {
            Some(own) => (own * 65536.0) as i32,
            None => {
                let units = face.advance(glyph) as i64;
                ((face.fixed_scale(size) * units + 32) >> 6) as i32
            }
        }
    }
}

/// The width of a space that a font has no glyph for, by its character: a part of the size, or what `Space` has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Space {
    Plain,
    Part(i32),
    /// 4/18 of the size.
    Mathematical,
    /// As wide as a digit, or a full stop.
    Figure,
    Punctuation,
    /// Half of a plain one.
    Narrow,
}

fn space(c: u32) -> Option<Space> {
    Some(match c {
        0x20 | 0xA0 => Space::Plain,
        0x2001 | 0x2003 | 0x3000 => Space::Part(1),
        0x2000 | 0x2002 => Space::Part(2),
        0x2004 => Space::Part(3),
        0x2005 => Space::Part(4),
        0x2006 => Space::Part(6),
        0x2007 => Space::Figure,
        0x2008 => Space::Punctuation,
        0x2009 => Space::Part(5),
        0x200A => Space::Part(16),
        0x202F => Space::Narrow,
        0x205F => Space::Mathematical,
        _ => return None,
    })
}

/// What comes next.
#[derive(Clone, Copy, Debug)]
enum Next {
    /// The lookup of this number in the plan, of GSUB or of GPOS, and whether some of the run is behind it already.
    Lookup(Of, usize, bool),
    Finish,
}

/// A run while it is shaped.
#[derive(Debug)]
pub struct Shaping {
    plan: Arc<Plan>,
    buffer: Buffer,
    /// The direction in which the lookups go, and the one that the run has.
    is_rtl: bool,
    size: f32,
    rounds: bool,
    next: Next,
    work: u64,
}

impl Face {
    fn plan(&self, run: &Run<'_>) -> Arc<Plan> {
        let of = |feature: &Feature| {
            let is_whole =
                feature.range.start <= run.range.start && feature.range.end >= run.range.end;
            let own = Feature {
                range: 0..0,
                ..feature.clone()
            };
            (own, is_whole)
        };
        let is_in = |feature: &&Feature| {
            feature.range.start < run.range.end && feature.range.end > run.range.start
        };
        let own: Vec<_> = run.features.iter().filter(is_in).map(of).collect();
        let plans = self.shapes.plans.lock();
        let mut plans = plans.unwrap_or_else(PoisonError::into_inner);
        let plan = plans.entry((run.script, run.is_rtl, own.clone()));
        let new = || Plan::new(&self.tables, &self.place, run.script, run.is_rtl, &own);
        plan.or_insert_with(|| Arc::new(new())).clone()
    }

    fn lookups(&self, of: Of) -> &[Option<Lookup>] {
        let both = self
            .shapes
            .lookups
            .get_or_init(|| Of::BOTH.map(|of| layout::lookups(self.tables.get(of.tag()), of)));
        &both[of as usize]
    }

    /// The glyphs of a text and their places.
    pub fn shape(&self, run: &Run<'_>) -> Shaped {
        let mut shaping = self.shaping(run);
        loop {
            if let Some(shaped) = shaping.step(self, u64::MAX) {
                return shaped;
            }
        }
    }

    /// The same by steps.
    pub fn shaping(&self, run: &Run<'_>) -> Shaping {
        let plan = self.plan(run);
        let read = |units: &[u16]| {
            let all = char::decode_utf16(units.iter().copied());
            all.map(|c| c.map_or(0xFFFD, u32::from)).collect::<Vec<_>>()
        };
        // As far as HarfBuzz looks.
        const AROUND: usize = 5;
        let before = &run.text[..run.range.start];
        let mut before = read(&before[before.len().saturating_sub(2 * AROUND)..]);
        before.reverse();
        let after = &run.text[run.range.end..];
        let after = read(&after[..after.len().min(2 * AROUND)]);
        let font = Font {
            face: self,
            size: run.size,
            around: [before, after].map(|mut own| {
                own.truncate(AROUND);
                own
            }),
            has_marks: plan.has_marks,
        };
        let units = &run.text[run.range.clone()];
        let mut at = run.range.start as u32;
        let mut buffer = Buffer::default();
        for c in char::decode_utf16(units.iter().copied()) {
            let (c, len) = c.map_or((0xFFFD, 1), |c| (u32::from(c), c.len_utf16() as u32));
            let mut info = Info::new(c, at);
            info.mask = plan.global;
            buffer.info.push(info);
            at += len;
        }
        let count = buffer.info.len();
        buffer.most = (count * 64).max(16384);
        let is_rtl = begin(&mut buffer, &font, run, &plan);
        let mut shaping = Shaping {
            is_rtl,
            size: run.size,
            rounds: run.rounds,
            next: Next::Lookup(Of::Gsub, 0, false),
            work: 4 * count as u64,
            plan,
            buffer,
        };
        shaping.classify(&Gdef::read(&self.tables));
        shaping
    }
}

/// From characters to the first glyphs. The direction in which the lookups go.
fn begin(buffer: &mut Buffer, font: &Font<'_>, run: &Run<'_>, plan: &Plan) -> bool {
    clusters(buffer);
    // Lookups are made for the direction of the script, but digits by themselves go from the left in each.
    let mut is_native_rtl = is_from_right(run.script);
    if is_native_rtl && !run.is_rtl {
        let has = |of: &dyn Fn(&Info) -> bool| buffer.info.iter().any(of);
        let has_digit = has(&|info| info.category == Category::Nd || is_flag(info.c));
        is_native_rtl = !has_digit || has(&|info| info.category.is_letter());
    }
    if is_native_rtl != run.is_rtl {
        buffer.reverse_clusters();
    }
    plan.script.prepare(buffer, font, plan);
    if run.is_rtl {
        // UAX #9 L4, by the character or by the feature that is for the others.
        let bits = plan.with(b"rtlm", 1);
        for info in &mut buffer.info {
            match mirrored(info.c).filter(|c| font.glyph(*c).is_some()) {
                Some(c) => info.c = c,
                None => info.mask |= bits,
            }
        }
    }
    normal::normalize(buffer, font, plan.script);
    fractions(buffer, plan, is_native_rtl);
    plan.script.masks(buffer, font, plan);
    for feature in run.features {
        let is_whole = feature.range.start <= run.range.start && feature.range.end >= run.range.end;
        let mask = plan.mask(&feature.tag);
        if is_whole || mask == 0 {
            continue;
        }
        let bits = plan.with(&feature.tag, feature.value);
        for info in &mut buffer.info {
            if feature.range.contains(&(info.cluster as usize)) {
                info.mask = info.mask & !mask | bits;
            }
        }
    }
    is_native_rtl
}

fn is_flag(c: u32) -> bool {
    (0x1F1E6..=0x1F1FF).contains(&c)
}

/// UAX #29 Grapheme Cluster Boundaries, as far as a cluster is not to come apart: a character with its marks, and an emoji of several.
fn clusters(buffer: &mut Buffer) {
    let mut i = 0;
    while i < buffer.info.len() {
        let c = buffer.info[i].c;
        let continues = match c {
            0x1F3FB..=0x1F3FF | 0xFF9E..=0xFF9F | 0xE0020..=0xE007F | 0x200D => true,
            _ if i > 0 && is_flag(c) => {
                let last = &buffer.info[i - 1];
                is_flag(last.c) && !last.has(is::CONTINUES)
            }
            _ => false,
        };
        if continues {
            buffer.info[i].is |= is::CONTINUES;
        }
        let next = buffer.info.get(i + 1);
        if c == 0x200D && next.is_some_and(|next| unicode::character::is_pictographic(next.c)) {
            i += 1;
            buffer.info[i].is |= is::CONTINUES;
        }
        i += 1;
    }
    let mut start = 0;
    for end in 1..=buffer.info.len() {
        let next = buffer.info.get(end);
        if !next.is_some_and(|next| next.has(is::CONTINUES)) {
            buffer.merge(start, end);
            start = end;
        }
    }
}

/// Digits around a fraction slash are its numerator and its denominator.
fn fractions(buffer: &mut Buffer, plan: &Plan, is_rtl: bool) {
    let [frac, numr, dnom] = [b"frac", b"numr", b"dnom"].map(|tag| plan.with(tag, 1));
    if frac == 0 && (numr == 0 || dnom == 0) {
        return;
    }
    let (mut before, mut after) = (numr | frac, frac | dnom);
    if is_rtl {
        std::mem::swap(&mut before, &mut after);
    }
    let is_digit = |info: &&Info| info.category == Category::Nd;
    for i in 0..buffer.info.len() {
        if buffer.info[i].c != 0x2044 {
            continue;
        }
        let start = i - buffer.info[..i].iter().rev().take_while(is_digit).count();
        let end = i + 1 + buffer.info[i + 1..].iter().take_while(is_digit).count();
        if start == i || end == i + 1 {
            continue;
        }
        buffer.hold(start, end);
        let own = buffer.info[start..end].iter_mut().zip(start..);
        for (info, at) in own {
            info.mask |= match at.cmp(&i) {
                std::cmp::Ordering::Less => before,
                std::cmp::Ordering::Equal => frac,
                std::cmp::Ordering::Greater => after,
            };
        }
    }
}

impl Shaping {
    /// Gives each glyph what GDEF says of it, or without GDEF what its character is.
    fn classify(&mut self, gdef: &Gdef<'_>) {
        for info in &mut self.buffer.info {
            let is_mark = info.category == Category::Mn && !info.has(is::IGNORABLE);
            let guess = if is_mark { props::MARK } else { props::BASE };
            info.props = gdef.props(info.glyph).unwrap_or(guess);
            self.buffer.digest.add(info.glyph);
        }
    }

    /// Goes on for so much work. The shape, once it is whole.
    pub fn step(&mut self, face: &Face, budget: u64) -> Option<Shaped> {
        let gdef = Gdef::read(&face.tables);
        let end = self.work.saturating_add(budget);
        loop {
            let Next::Lookup(of, number, is_begun) = self.next else {
                return Some(self.finish(face));
            };
            let all = match of {
                Of::Gsub => &self.plan.gsub,
                Of::Gpos => &self.plan.gpos,
            };
            let Some(asked) = all.get(number).copied() else {
                self.next = match of {
                    Of::Gsub => {
                        self.place(face);
                        Next::Lookup(Of::Gpos, 0, false)
                    }
                    Of::Gpos => Next::Finish,
                };
                continue;
            };
            let lookups = face.lookups(of);
            let lookup = lookups.get(usize::from(asked.lookup));
            let lookup = lookup.and_then(Option::as_ref);
            self.work += 1;
            let is_near = |lookup: &&Lookup| lookup.digest.may_meet(&self.buffer.digest);
            let Some(lookup) = lookup.filter(is_near).filter(|_| !self.buffer.is_full) else {
                self.next = Next::Lookup(of, number + 1, false);
                continue;
            };
            let is_reversed = of == Of::Gsub && lookup.kind == gsub::REVERSED;
            if !is_begun {
                match (of, is_reversed) {
                    (Of::Gsub, false) => self.buffer.begin(),
                    (_, true) => self.buffer.at = self.buffer.info.len(),
                    _ => self.buffer.at = 0,
                }
            }
            let scale = Scale::new(self.size, face.units_per_em);
            let table = (face.tables.get(of.tag()), lookups);
            let mut on = Apply::new(
                of,
                table,
                &gdef,
                (scale, &face.place),
                self.is_rtl,
                &mut self.buffer,
                asked,
            );
            let mut spent = self.work;
            let is_through = loop {
                if on.buffer.is_full {
                    break true;
                }
                if is_reversed {
                    if on.buffer.at == 0 {
                        break true;
                    }
                    on.buffer.at -= 1;
                } else if on.buffer.at >= on.buffer.info.len() {
                    break true;
                }
                spent += 1;
                let info = *on.buffer.now();
                let did = lookup.digest.may_have(info.glyph) && on.is_for(&info) && on.once();
                if !did && !is_reversed {
                    on.buffer.next();
                }
                if spent + on.work >= end {
                    break false;
                }
            };
            self.work = spent + on.work;
            if !is_through {
                self.next = Next::Lookup(of, number, true);
                return None;
            }
            if self.buffer.is_apart {
                self.buffer.end();
            }
            self.next = Next::Lookup(of, number + 1, false);
        }
    }

    fn font<'a>(&self, face: &'a Face) -> Font<'a> {
        Font {
            face,
            size: self.size,
            around: Default::default(),
            has_marks: self.plan.has_marks,
        }
    }

    /// Where glyphs stand before GPOS says more of them.
    fn place(&mut self, face: &Face) {
        let font = self.font(face);
        let own = self.buffer.info.iter();
        self.buffer.pos = own
            .map(|info| Position {
                advance: font.advance(info.glyph),
                ..Position::default()
            })
            .collect();
        self.buffer.digest = layout::Digest::default();
        let size = Scale::new(self.size, face.units_per_em).size;
        for (info, pos) in self.buffer.info.iter().zip(&mut self.buffer.pos) {
            self.buffer.digest.add(info.glyph);
            if !info.has(is::SPACE) || info.props & props::LIGATED != 0 {
                continue;
            }
            let of = |c: char| font.glyph(c.into()).map(|glyph| font.advance(glyph));
            pos.advance = match space(info.c).expect("it is one") {
                Space::Plain => pos.advance,
                Space::Part(part) => (size + part / 2) / part,
                Space::Mathematical => (i64::from(size) * 4 / 18) as i32,
                Space::Figure => ('0'..='9').find_map(of).unwrap_or(pos.advance),
                Space::Punctuation => of('.').or_else(|| of(',')).unwrap_or(pos.advance),
                Space::Narrow => pos.advance / 2,
            };
        }
    }

    /// Behind all lookups.
    fn finish(&mut self, face: &Face) -> Shaped {
        let (plan, buffer) = (self.plan.clone(), &mut self.buffer);
        let scale = Scale::new(self.size, face.units_per_em);
        if plan.is_old && plan.kerns != 0 {
            // Pairs are read from the left.
            if self.is_rtl {
                buffer.reverse();
            }
            kern::apply(buffer, &face.tables, scale, plan.kerns);
            if self.is_rtl {
                buffer.reverse();
            }
        }
        // Without GPOS a mark hangs over the letter before it.
        let hangs = !plan.has_gpos && !self.is_rtl;
        if !plan.script.has_wide_marks() {
            for (info, pos) in buffer.info.iter().zip(&mut buffer.pos) {
                if info.is_mark_glyph() {
                    if hangs {
                        pos.offset[0] = pos.offset[0].saturating_sub(pos.advance);
                    }
                    pos.advance = 0;
                }
            }
        }
        for (info, pos) in buffer.info.iter().zip(&mut buffer.pos) {
            if info.is_ignored() {
                (pos.advance, pos.offset[0]) = (0, 0);
            }
        }
        gpos::settle(&mut buffer.pos, self.is_rtl);
        let font = Font {
            face,
            size: self.size,
            around: Default::default(),
            has_marks: plan.has_marks,
        };
        if !plan.has_gpos && plan.script.is_helped() {
            marks::apply(buffer, &font, scale, self.is_rtl);
        }
        if self.is_rtl {
            buffer.reverse();
        }
        let blank = font.glyph(0x20);
        let mut glyphs = Vec::with_capacity(buffer.info.len());
        let mut start = 0;
        for (i, (info, pos)) in buffer.info.iter().zip(&buffer.pos).enumerate() {
            let mut glyph = info.glyph;
            if info.is_ignored() {
                let Some(blank) = blank else {
                    continue;
                };
                glyph = blank;
            }
            let part = |v: i32| v as f32 / 65536.0;
            let advance = part(pos.advance);
            if i > 0 && buffer.info[i - 1].cluster != info.cluster {
                start = i;
            }
            let own = buffer.info[start..].iter();
            let mut own = own.take_while(|other| other.cluster == info.cluster);
            glyphs.push(Placed {
                glyph,
                cluster: info.cluster,
                advance: [
                    if self.rounds {
                        advance.round()
                    } else {
                        advance
                    },
                    0.0,
                ],
                offset: [part(pos.offset[0]), -part(pos.offset[1])],
                is_safe_to_break: !own.any(|info| info.is_unsafe),
            });
        }
        Shaped {
            glyphs,
            work: self.work,
        }
    }
}
