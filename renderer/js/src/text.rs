//! Texts made at run time: ECMAScript §6.1.4 The String Type, whose values are sequences of 16-bit units. A text is a
//! name of the store, a short row of units, or built of others: joining and cutting make one record and look at no unit.
//! Where an unknown's text goes into another, a part says so, so that every unit of a text tells which unit of which
//! unknown it came from. A text without such a part pays nothing for that.

use crate::object::tag;
use crate::operate::Fault;
use crate::origin::{Bound, Cutting, Places, Window};
use crate::store::{Name, Store};
use crate::unknown::Unknown;
use renderer_base::{Text, decode};
use renderer_content::store::{LONGEST_INDEX, index_of};
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use std::ops::Range;

record! {
    /// A short text: its units packed into words, eight bytes or four units a word.
    pub struct Leaf = 8 {
        wide: u16,
        len: u32,
        words: [u64],
    }
}

record! {
    /// A long text in one piece: the list of its form has it.
    pub struct Flat = 9 {
        wide: u16,
        len: u32,
        latin1: List<u8>,
        units: List<u16>,
    }
}

record! {
    /// Two texts, one behind the other. Once it was laid flat, `left` is the whole, and `right` is a hole, or the `Pieces`
    /// it had if a part lies in it.
    pub struct Join = 10 {
        marks: u16,
        len: u32,
        left: Value,
        right: Value,
    }
}

record! {
    /// The two texts of a join that was laid flat, which still say where its units came from.
    pub struct Pieces = 14 {
        gap: u16,
        gap2: u32,
        left: Value,
        right: Value,
    }
}

record! {
    /// `len` units of `of` from `start` on. It is never a cut of a cut.
    pub struct Cut = 11 {
        marks: u16,
        len: u32,
        gap: u32,
        start: u32,
        of: Value,
        /// Between which places it was cut, where that is known and a part lies in it: `start` and `len` are those of this text.
        window: Ref<Window>,
    }
}

record! {
    /// Units that an unknown gave: `from_len` units of its text from `start` on. They are these units themselves, or
    /// with `made`, as from a decoder or a change of case, others made of them, which `units` holds.
    pub struct Part = 12 {
        made: u16,
        len: u32,
        start: u32,
        from_len: u32,
        of: Ref<Unknown>,
        units: Value,
    }
}

record! {
    /// The text that another with a part in it is read as: see [`Reading`].
    pub struct Decoded = 43 {
        reading: u16,
        len: u32,
        /// An unknown that has a part in it.
        of: Ref<Unknown>,
        from: Value,
        units: Value,
    }
}

/// In `marks`: a part lies somewhere in the text; some of its units do not fit a byte.
const PARTS: u16 = 1;
const WIDE: u16 = 2;

/// Units up to which two texts are joined into a new row, which then takes no more than the join would.
const SHORT: u32 = 24;
/// Units up to which a step reads a text whole, whatever it is built of.
pub const PIECE: usize = 64;

/// What a text is made of.
#[derive(Clone, Copy, Debug)]
enum Form {
    Name(Name),
    Leaf(Ref<Leaf>),
    Flat(Ref<Flat>),
    Join(Value, Value),
    /// A join laid flat: the whole, and the `Pieces` or a hole.
    Laid(Value, Value),
    Cut {
        of: Value,
        start: u32,
    },
    Part(Ref<Part>),
    Decoded(Ref<Decoded>),
}

/// A run of units of a text: `len` of them at `at`, which are `from_len` units of `of`'s text at `from`, or were made
/// of those.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub at: u32,
    pub len: u32,
    pub of: Ref<Unknown>,
    pub from: u32,
    pub from_len: u32,
    pub made: bool,
}

pub fn is_text(v: Value) -> bool {
    v.as_name().is_some() || v.tag() == tag::TEXT
}

fn handle<T: ?Sized>(r: Ref<T>) -> Value {
    Value::handle::<{ tag::TEXT }, T>(r)
}

/// The record of a text that is no name, and its kind.
#[inline(always)]
#[track_caller]
fn record(mem: &Mem, v: Value) -> (u8, Ref<Leaf>) {
    let Some(r) = v.as_handle::<{ tag::TEXT }, Leaf>() else {
        panic!("a text is wanted, and no unknown and nothing that is still to be converted");
    };
    (mem.kind_of(r), r)
}

#[track_caller]
fn form(mem: &Mem, v: Value) -> Form {
    if let Some(name) = v.as_name() {
        return Form::Name(Name(name));
    }
    let (kind, r) = record(mem, v);
    match kind {
        8 => Form::Leaf(r),
        9 => Form::Flat(r.cast()),
        10 => {
            let join = mem.get::<Join>(r.cast());
            if join.right == Value::HOLE || join.right.tag() == tag::STATE {
                Form::Laid(join.left, join.right)
            } else {
                Form::Join(join.left, join.right)
            }
        }
        11 => {
            let cut = mem.get::<Cut>(r.cast());
            Form::Cut {
                of: cut.of,
                start: cut.start,
            }
        }
        12 => Form::Part(r.cast()),
        43 => Form::Decoded(r.cast()),
        kind => panic!("a text's handle names a record of kind {kind}"),
    }
}

/// Its length in units, and its marks.
#[track_caller]
fn head(store: &Store, mem: &Mem, v: Value) -> (u32, u16) {
    let wide = |wide| if wide { WIDE } else { 0 };
    if let Some(name) = v.as_name() {
        let text = store.text(Name(name));
        return (text.len() as u32, wide(matches!(text, Text::Units(_))));
    }
    let (kind, r) = record(mem, v);
    match kind {
        8 => (mem.get(r).len, wide(mem.get(r).wide != 0)),
        9 => {
            let flat = mem.get::<Flat>(r.cast());
            (flat.len, wide(flat.wide != 0))
        }
        10 => {
            let join = mem.get::<Join>(r.cast());
            (join.len, join.marks)
        }
        11 => {
            let cut = mem.get::<Cut>(r.cast());
            (cut.len, cut.marks)
        }
        // What a part's units are is asked where they are read.
        12 => (mem.get::<Part>(r.cast()).len, PARTS | WIDE),
        43 => (mem.get::<Decoded>(r.cast()).len, PARTS | WIDE),
        kind => panic!("a text's handle names a record of kind {kind}"),
    }
}

#[track_caller]
pub fn len(store: &Store, mem: &Mem, v: Value) -> u32 {
    head(store, mem, v).0
}

/// A new short text of these units.
pub fn short(mem: &mut Mem, units: &[u16]) -> Value {
    if units.is_empty() {
        return Value::name(Name::EMPTY.0);
    }
    if let [unit] = units
        && let Ok(unit) = u8::try_from(*unit)
    {
        return Value::name(Name::of_unit(unit).0);
    }
    debug_assert!(units.len() <= PIECE, "a long text is a flat one");
    let wide = units.iter().any(|u| *u > 0xFF);
    let (bits, each) = if wide { (16, 4) } else { (8, 8) };
    let (r, leaf) = mem.make::<Leaf>(units.len().div_ceil(each));
    leaf.wide = u16::from(wide);
    leaf.len = units.len() as u32;
    for (word, units) in leaf.words.iter_mut().zip(units.chunks(each)) {
        for unit in units.iter().rev() {
            *word = *word << bits | u64::from(*unit);
        }
    }
    handle(r)
}

/// A new short text of these Latin-1 bytes, at most `PIECE`.
pub fn row(mem: &mut Mem, bytes: &[u8]) -> Value {
    if bytes.is_empty() {
        return Value::name(Name::EMPTY.0);
    }
    if let [unit] = bytes {
        return Value::name(Name::of_unit(*unit).0);
    }
    debug_assert!(bytes.len() <= PIECE, "a long text is a flat one");
    let (r, leaf) = mem.make::<Leaf>(bytes.len().div_ceil(8));
    leaf.len = bytes.len() as u32;
    for (word, bytes) in leaf.words.iter_mut().zip(bytes.chunks(8)) {
        let mut eight = [0; 8];
        eight[..bytes.len()].copy_from_slice(bytes);
        *word = u64::from_le_bytes(eight);
    }
    handle(r)
}

/// A new text of these Latin-1 bytes, however many.
pub fn of_latin1(mem: &mut Mem, bytes: &[u8]) -> Value {
    if bytes.len() <= PIECE {
        return row(mem, bytes);
    }
    let len = u32::try_from(bytes.len()).expect("a text has at most 2^32 units");
    let list = List::with_room(mem, len).extend(mem, bytes.iter().copied());
    let (r, flat) = mem.make::<Flat>(0);
    (flat.len, flat.latin1) = (len, list);
    handle(r)
}

/// A text that a machine writes a piece at a time. It is a value once it ends.
impl Flat {
    pub fn begin(mem: &mut Mem) -> Ref<Flat> {
        mem.make::<Flat>(0).0
    }

    pub fn write(mem: &mut Mem, r: Ref<Flat>, units: &[u16]) {
        let flat = mem.edit(r);
        let (latin1, wide) = (&mut flat.latin1, &mut flat.units);
        let (mut latin1, mut wide) = (std::mem::take(latin1), std::mem::take(wide));
        let is_wide = flat.wide != 0;
        if !is_wide && units.iter().all(|unit| *unit <= 0xFF) {
            latin1 = latin1.extend(mem, units.iter().map(|unit| *unit as u8));
        } else {
            if !is_wide {
                let narrow = latin1;
                for i in 0..narrow.len() {
                    let unit = narrow.get(mem, i).expect("inside the list");
                    wide = wide.push(mem, unit.into());
                }
                latin1 = List::default();
            }
            wide = wide.extend(mem, units.iter().copied());
        }
        let len = latin1.len() + wide.len();
        let flat = mem.edit(r);
        (flat.wide, flat.len) = (u16::from(!wide.is_empty()), len);
        (flat.latin1, flat.units) = (latin1, wide);
    }

    pub fn end(mem: &mut Mem, r: Ref<Flat>) -> Value {
        let len = mem.get(r).len as usize;
        if len > PIECE {
            return handle(r);
        }
        let view = View::Flat(r, 0);
        let units: Vec<u16> = (0..len as u32).map(|i| view.unit(mem, i)).collect();
        short(mem, &units)
    }
}

/// A new text of what the engine itself writes.
pub fn of_str(mem: &mut Mem, text: &str) -> Value {
    if text.is_ascii() {
        return of_latin1(mem, text.as_bytes());
    }
    of_units(mem, &text.encode_utf16().collect::<Vec<_>>())
}

/// The code point of a text at a unit inside of it, and how many units it has: ECMAScript §11.1.4 CodePointAt ( string,
/// position ).
pub fn character(store: &Store, mem: &Mem, v: Value, at: u32) -> (u32, u32) {
    let mut units = [0; 2];
    let count = (len(store, mem, v) - at).min(2);
    read(store, mem, v, at, &mut units[..count as usize]);
    match units {
        [lead @ 0xD800..=0xDBFF, trail @ 0xDC00..=0xDFFF] if count == 2 => {
            let code = ((u32::from(lead) - 0xD800) << 10) + (u32::from(trail) - 0xDC00) + 0x1_0000;
            (code, 2)
        }
        [unit, _] => (u32::from(unit), 1),
    }
}

/// A new text of these units, however many.
pub fn of_units(mem: &mut Mem, units: &[u16]) -> Value {
    if units.len() <= PIECE {
        return short(mem, units);
    }
    long(mem, units)
}

/// `of_units` past `PIECE`.
#[inline(never)]
fn long(mem: &mut Mem, units: &[u16]) -> Value {
    let len = u32::try_from(units.len()).expect("a text has at most 2^32 units");
    let wide = units.iter().any(|unit| *unit > 0xFF);
    let (r, flat) = mem.make::<Flat>(0);
    (flat.wide, flat.len) = (u16::from(wide), len);
    if wide {
        let list = List::with_room(mem, len).extend(mem, units.iter().copied());
        mem.edit(r).units = list;
    } else {
        let list = List::with_room(mem, len).extend(mem, units.iter().map(|unit| *unit as u8));
        mem.edit(r).latin1 = list;
    }
    handle(r)
}

/// The name `v` is, or is a cut of, and which units of it: a text whose units the store keeps in a row.
#[track_caller]
pub fn content(store: &Store, mem: &Mem, v: Value) -> Option<(Name, u32, u32)> {
    let length = len(store, mem, v);
    match form(mem, v) {
        Form::Name(name) => Some((name, 0, length)),
        Form::Cut { of, start } => of.as_name().map(|name| (Name(name), start, length)),
        _ => None,
    }
}

/// Whether some of its units came from an unknown.
#[track_caller]
pub fn has_parts(store: &Store, mem: &Mem, v: Value) -> bool {
    head(store, mem, v).1 & PARTS != 0
}

/// The length past which Chromium throws "Invalid string length": V8's String::kMaxLength on a machine of 64 bits.
pub const LONGEST: u32 = 536_870_888;

/// `left` and `right` as one text: ECMAScript §6.1.4 "string-concatenation".
pub fn join(store: &Store, mem: &mut Mem, left: Value, right: Value) -> Result<Value, Fault> {
    let ((a, some), (b, other)) = (head(store, mem, left), head(store, mem, right));
    // An empty part stays: it says where the units would be that another text of its source has.
    if a == 0 && some & PARTS == 0 {
        return Ok(right);
    }
    if b == 0 && other & PARTS == 0 {
        return Ok(left);
    }
    let marks = some | other;
    let len = a.checked_add(b).filter(|len| *len <= LONGEST);
    let len = len.ok_or(Fault::Range("Invalid string length"))?;
    if len <= SHORT && marks & PARTS == 0 {
        let mut units = [0; SHORT as usize];
        read(store, mem, left, 0, &mut units[..a as usize]);
        read(store, mem, right, 0, &mut units[a as usize..len as usize]);
        return Ok(short(mem, &units[..len as usize]));
    }
    let (r, new) = mem.make::<Join>(0);
    (new.marks, new.len, new.left, new.right) = (marks, len, left, right);
    Ok(handle(r))
}

/// How a text is read as another, unit by unit.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Reading {
    /// It is spelled with escapes, where a `+` is a space if so.
    Escapes { plus: bool },
    /// In capitals, or in small letters.
    Case { upper: bool },
}

impl Reading {
    const ALL: [Reading; 4] = [
        Reading::Escapes { plus: false },
        Reading::Escapes { plus: true },
        Reading::Case { upper: false },
        Reading::Case { upper: true },
    ];
}

/// The text that `v` spells with escapes, or `None` where it spells none: see `renderer_base::decode`.
///
/// Residual: it is read in one go. The diff that gives the solver's own work a machine does so at the quantum; until then a
/// text of megabytes is decoded in one step.
pub fn decode(store: &Store, mem: &mut Mem, v: Value, plus: bool) -> Option<Value> {
    let units = decode::decoded(whole(store, mem, v).units(), plus)?;
    let units = of_units(mem, &units);
    Some(read_as(store, mem, v, units, Reading::Escapes { plus }))
}

/// `units`, which say that they are what `v` is read as, where an unknown has a part in that.
pub fn read_as(store: &Store, mem: &mut Mem, v: Value, units: Value, reading: Reading) -> Value {
    let all = len(store, mem, v);
    let of = runs(store, mem, v, 0, all).first().map(|run| run.of);
    let Some(of) = of else {
        return units;
    };
    let len = len(store, mem, units);
    let number = Reading::ALL.iter().position(|of| *of == reading);
    let (r, new) = mem.make::<Decoded>(0);
    new.reading = number.expect("one of all") as u16;
    (new.len, new.of, new.from, new.units) = (len, of, v, units);
    handle(r)
}

/// The units of `v` between two places.
pub fn cut_at(store: &Store, mem: &mut Mem, v: Value, from: Bound, to: Bound) -> Value {
    cut_as(store, mem, v, Cutting::Places(Places::between(from, to)))
}

/// The units of `v` between two places, which are the same places of any text in its stead.
pub fn cut_as(store: &Store, mem: &mut Mem, v: Value, cutting: Cutting) -> Value {
    let (all, marks) = head(store, mem, v);
    let (start, len) = match cutting {
        Cutting::Places(places) => places.of(all),
        Cutting::Split(split) => split.of(&whole(store, mem, v).units().collect::<Vec<_>>()),
        Cutting::Group(of) => (of.from, of.count),
    };
    if marks & PARTS == 0 {
        return cut(store, mem, v, start, len);
    }
    // A cut of a cut takes its units from the whole, and is said to be cut from that too where one cut says so.
    let (of, first, window) = match form(mem, v) {
        Form::Cut { of, start: first } => {
            let r: Ref<Cut> = v.as_handle::<{ tag::TEXT }, _>().expect("a text");
            let outer = mem.get(r).window.some().map(|r| mem.get(r));
            (
                of,
                first,
                outer.and_then(|outer| Some((outer.from, outer.cutting().then(cutting)?))),
            )
        }
        _ => (v, 0, None),
    };
    let (from, cutting) = window.unwrap_or((v, cutting));
    let window = Window::make(mem, from, cutting);
    let (r, new) = mem.make::<Cut>(0);
    (new.marks, new.len, new.start, new.of) = (marks, len, first + start, of);
    new.window = window;
    handle(r)
}

/// `len` units of `v` from `start` on, which lie inside it.
pub fn cut(store: &Store, mem: &mut Mem, v: Value, start: u32, len: u32) -> Value {
    let (all, marks) = head(store, mem, v);
    assert!(
        start.checked_add(len).is_some_and(|end| end <= all),
        "a cut past a text's end"
    );
    if len == all {
        return v;
    }
    if len == 0 && marks & PARTS == 0 {
        return Value::name(Name::EMPTY.0);
    }
    if len == 1
        && marks & PARTS == 0
        && let Some(unit) = unit(store, mem, v, start)
    {
        return short(mem, &[unit]);
    }
    if len <= SHORT && marks & PARTS == 0 {
        let mut units = [0; SHORT as usize];
        read(store, mem, v, start, &mut units[..len as usize]);
        return short(mem, &units[..len as usize]);
    }
    let (of, start) = match form(mem, v) {
        Form::Cut { of, start: first } => (of, first + start),
        // A join that may still be laid flat is cut itself, so that the cut finds the flat text then.
        _ => (v, start),
    };
    let (r, new) = mem.make::<Cut>(0);
    (new.marks, new.len, new.start, new.of) = (marks, len, start, of);
    handle(r)
}

/// `len` units of the name `of` from `start` on, which lie inside it: `cut` for who has the units at hand. `wide` says that
/// the name has units that do not fit a byte.
#[inline]
pub fn cut_name(mem: &mut Mem, of: Name, start: u32, len: u32, wide: bool) -> Value {
    let (r, new) = mem.make::<Cut>(0);
    new.marks = if wide { WIDE } else { 0 };
    (new.len, new.start, new.of) = (len, start, Value::name(of.0));
    handle(r)
}

/// The text of the unknown `of`, whose units are those of `units`. Where parts lie in those, they say where each came from.
pub fn part(store: &Store, mem: &mut Mem, of: Ref<Unknown>, units: Value) -> Value {
    let len = len(store, mem, units);
    let (r, new) = mem.make::<Part>(0);
    (new.len, new.from_len, new.of, new.units) = (len, len, of, units);
    handle(r)
}

/// The units of an unknown's text that say themselves where each came from.
fn parted(store: &Store, mem: &Mem, v: Value) -> Option<Value> {
    let part = v.as_name().is_none().then(|| form(mem, v));
    let Some(Form::Part(r)) = part else {
        return None;
    };
    Some(mem.get(r).units).filter(|units| has_parts(store, mem, *units))
}

/// The unknown whose whole text `v` is, as `part` made it.
pub fn unknown_of(mem: &Mem, v: Value) -> Option<Ref<Unknown>> {
    match v.as_name().is_none().then(|| form(mem, v)) {
        Some(Form::Part(r)) if mem.get(r).made == 0 && mem.get(r).start == 0 => Some(mem.get(r).of),
        _ => None,
    }
}

/// A text of the page that stands in the place of the unknown `of`: the path holds them to be one.
pub fn in_place_of(store: &Store, mem: &mut Mem, of: Ref<Unknown>, text: Value) -> Value {
    let len = len(store, mem, text);
    let (r, new) = mem.make::<Part>(0);
    (new.made, new.len, new.of, new.units) = (1, len, of, text);
    handle(r)
}

/// The pieces that the units from `start` on, `len` of them, lie in, the first last: one piece taken apart by a step.
#[derive(Clone, Copy)]
struct Piece {
    of: Value,
    start: u32,
    len: u32,
}

impl Piece {
    /// Two pieces where this one is a join, or the one it is a cut of; none if it has its own units.
    fn apart(self, store: &Store, mem: &Mem) -> Option<(Piece, Option<Piece>)> {
        let Piece { of, start, len } = self;
        match form(mem, of) {
            Form::Laid(whole, _) => Some((
                Piece {
                    of: whole,
                    start,
                    len,
                },
                None,
            )),
            Form::Join(left, right) => {
                let (one, two) = halves(store, mem, self, left, right);
                Some((one, two))
            }
            Form::Cut { of, start: first } => Some((
                Piece {
                    of,
                    start: first + start,
                    len,
                },
                None,
            )),
            Form::Part(r) => Some((
                Piece {
                    of: mem.get(r).units,
                    start,
                    len,
                },
                None,
            )),
            Form::Decoded(r) => Some((
                Piece {
                    of: mem.get(r).units,
                    start,
                    len,
                },
                None,
            )),
            Form::Name(_) | Form::Leaf(_) | Form::Flat(_) => None,
        }
    }
}

/// The parts of `piece`, a piece of `left` with `right` behind it, that lie in each: the first is none only if the second is
/// all of it.
fn halves(
    store: &Store,
    mem: &Mem,
    piece: Piece,
    left: Value,
    right: Value,
) -> (Piece, Option<Piece>) {
    let Piece { start, len, .. } = piece;
    let first = self::len(store, mem, left);
    let before = first.saturating_sub(start).min(len);
    let one = Piece {
        of: left,
        start,
        len: before,
    };
    let two = Piece {
        of: right,
        start: start.saturating_sub(first),
        len: len - before,
    };
    match (one.len, two.len) {
        (_, 0) => (one, None),
        (0, _) => (two, None),
        _ => (one, Some(two)),
    }
}

/// The units of a piece of a text that has its own, from its start on, as many as `into` has room for.
fn own_units(store: &Store, mem: &Mem, piece: Piece, into: &mut [u16]) {
    let start = piece.start as usize;
    let from = start..start + into.len();
    match form(mem, piece.of) {
        Form::Name(name) => match store.text(name) {
            Text::Latin1(bytes) => {
                for (into, byte) in into.iter_mut().zip(&bytes[from]) {
                    *into = u16::from(*byte);
                }
            }
            Text::Units(units) => into.copy_from_slice(&units[from]),
        },
        Form::Leaf(r) => {
            let leaf = mem.get(r);
            assert!(from.end <= leaf.len as usize, "a unit past a text's end");
            if leaf.wide == 0 && start.is_multiple_of(8) {
                for (into, word) in into.chunks_mut(8).zip(&leaf.words[start / 8..]) {
                    let bytes = word.to_le_bytes().map(u16::from);
                    match <&mut [u16; 8]>::try_from(&mut *into) {
                        Ok(into) => *into = bytes,
                        Err(_) => into.copy_from_slice(&bytes[..into.len()]),
                    }
                }
                return;
            }
            let (bits, each) = if leaf.wide != 0 { (16, 4) } else { (8, 8) };
            for (into, i) in into.iter_mut().zip(from) {
                *into =
                    (leaf.words[i / each] >> (i % each * bits)) as u16 & (0xFFFF >> (16 - bits));
            }
        }
        Form::Flat(r) => {
            let flat = mem.get(r);
            let (wide, latin1, units) = (flat.wide != 0, *flat.latin1, *flat.units);
            let from = from.start as u32..from.end as u32;
            let mut into = into.iter_mut();
            let mut put = |unit| *into.next().expect("as many as were asked") = unit;
            match wide {
                true => units.each(mem, from, put),
                false => latin1.each(mem, from, |unit| put(unit.into())),
            }
        }
        form => unreachable!("{form:?} has no units of its own"),
    }
}

/// Whether two texts are equal, where both are rows or one is a name: a word at a time, without reading units.
pub fn same_rows(store: &Store, mem: &Mem, a: Value, b: Value) -> Option<bool> {
    let row = |v: Value| {
        let r = v.as_handle::<{ tag::TEXT }, Leaf>()?;
        (mem.kind_of(r) == 8).then(|| mem.get(r))
    };
    // A text is wide only if one of its units is, so equal ones have one form.
    let (row, name) = match (row(a), row(b)) {
        (Some(a), Some(b)) => {
            return Some(a.wide == b.wide && a.len == b.len && a.words == b.words);
        }
        (Some(a), None) => (a, b.as_name()?),
        (None, Some(b)) => (b, a.as_name()?),
        (None, None) => return None,
    };
    let text = store.text(Name(name));
    let Text::Latin1(bytes) = text else {
        return if row.wide == 0 { Some(false) } else { None };
    };
    if row.wide != 0 || bytes.len() != row.len as usize {
        return Some(false);
    }
    let mut chunks = bytes.chunks(8).zip(&row.words);
    Some(chunks.all(|(bytes, word)| {
        let mut eight = [0; 8];
        eight[..bytes.len()].copy_from_slice(bytes);
        u64::from_le_bytes(eight) == *word
    }))
}

/// Reads the units from `start` on into `into`, at most `PIECE` of them. A short text is built of few pieces, since a
/// join of short ones is a row, and one of a long text's pieces is found from its flat form: `lay_flat` comes first.
#[track_caller]
pub fn read(store: &Store, mem: &Mem, v: Value, start: u32, into: &mut [u16]) {
    if into.is_empty() {
        return;
    }
    let mut whole = Piece {
        of: v,
        start,
        len: into.len() as u32,
    };
    // Most texts are one row, or a cut or a part of one.
    while let Some((one, two)) = whole.apart(store, mem) {
        if two.is_some() {
            return read_pieces(store, mem, whole, into);
        }
        whole = one;
    }
    own_units(store, mem, whole, into);
}

/// The unit at `at`, where the text has one there and is of one row, as nearly every one is whose units a page counts through.
#[inline]
pub fn unit(store: &Store, mem: &Mem, v: Value, at: u32) -> Option<u16> {
    let (mut v, mut at) = (v, at as usize);
    loop {
        if let Some(name) = v.as_name() {
            return store.text(Name(name)).unit(at);
        }
        let (kind, r) = record(mem, v);
        match kind {
            8 => {
                let leaf = mem.get(r);
                return (at < leaf.len as usize).then(|| match leaf.wide {
                    0 => (leaf.words[at / 8] >> (at % 8 * 8)) as u8 as u16,
                    _ => (leaf.words[at / 4] >> (at % 4 * 16)) as u16,
                });
            }
            9 => {
                let flat = mem.get::<Flat>(r.cast());
                return match flat.wide {
                    0 => flat.latin1.get(mem, at as u32).map(u16::from),
                    _ => flat.units.get(mem, at as u32),
                };
            }
            10 => {
                let join = mem.get::<Join>(r.cast());
                if join.right != Value::HOLE || at >= join.len as usize {
                    return None;
                }
                v = join.left;
            }
            11 => {
                let cut = mem.get::<Cut>(r.cast());
                if at >= cut.len as usize {
                    return None;
                }
                (v, at) = (cut.of, at + cut.start as usize);
            }
            _ => return None,
        }
    }
}

/// Units that lie in a row, each a byte.
#[derive(Clone, Copy)]
enum Bytes<'s> {
    Name(&'s [u8]),
    /// From this one of the list on.
    Flat(Cells<u8>, u32),
}

impl Bytes<'_> {
    fn eight(self, mem: &Mem, at: u32) -> u64 {
        match self {
            Bytes::Name(bytes) => {
                let bytes = &bytes[at as usize..][..8];
                u64::from_le_bytes(bytes.try_into().expect("eight of them"))
            }
            Bytes::Flat(list, start) => list.eight(mem, start + at),
        }
    }
}

fn bytes<'s>(store: &'s Store, mem: &Mem, v: Value) -> Option<Bytes<'s>> {
    let (mut v, mut start) = (v, 0);
    loop {
        v = match form(mem, v) {
            Form::Name(name) => {
                let Text::Latin1(bytes) = store.text(name) else {
                    return None;
                };
                return Some(Bytes::Name(&bytes[start as usize..]));
            }
            Form::Flat(r) => {
                let flat = mem.get(r);
                return (flat.wide == 0).then(|| Bytes::Flat(*flat.latin1, start));
            }
            Form::Laid(whole, Value::HOLE) => whole,
            Form::Cut { of, start: first } => {
                start += first;
                of
            }
            _ => return None,
        };
    }
}

/// The units of a text that are bytes of the store.
pub fn bytes_of<'s>(store: &'s Store, mem: &Mem, v: Value) -> Option<&'s [u8]> {
    match bytes(store, mem, v)? {
        Bytes::Name(bytes) => Some(&bytes[..len(store, mem, v) as usize]),
        Bytes::Flat(..) => None,
    }
}

/// Whether two texts have the same units at these places, which lie inside both, eight at a time: none where they are not in rows of bytes.
pub fn are_alike(store: &Store, mem: &Mem, [a, b]: [Value; 2], places: Range<u32>) -> Option<bool> {
    let (a, b) = (bytes(store, mem, a)?, bytes(store, mem, b)?);
    let last = places
        .end
        .checked_sub(8)
        .filter(|last| *last >= places.start)?;
    let is_same = |at| a.eight(mem, at) == b.eight(mem, at);
    // The last eight may have some of those before them.
    let mut all = places.step_by(8).map(|at| at.min(last));
    Some(all.all(is_same))
}

/// The units of a short text or of one that was laid flat, for a step that reads them here and there.
pub enum View<'s> {
    Short([u16; PIECE]),
    Latin1(&'s [u8]),
    Units(&'s [u16]),
    /// From this unit of a flat text on.
    Flat(Ref<Flat>, u32),
}

#[track_caller]
pub fn view<'s>(store: &'s Store, mem: &Mem, v: Value) -> View<'s> {
    let len = len(store, mem, v);
    if len as usize <= PIECE {
        let mut units = [0; PIECE];
        read(store, mem, v, 0, &mut units[..len as usize]);
        return View::Short(units);
    }
    let mut whole = Piece {
        of: v,
        start: 0,
        len,
    };
    while let Some((one, two)) = whole.apart(store, mem) {
        assert!(two.is_none(), "a long text in pieces is laid flat first");
        whole = one;
    }
    let from = whole.start as usize..(whole.start + len) as usize;
    match form(mem, whole.of) {
        Form::Name(name) => match store.text(name) {
            Text::Latin1(bytes) => View::Latin1(&bytes[from]),
            Text::Units(units) => View::Units(&units[from]),
        },
        Form::Flat(r) => View::Flat(r, whole.start),
        form => unreachable!("{form:?} is no long text's"),
    }
}

impl View<'_> {
    #[inline]
    pub fn unit(&self, mem: &Mem, at: u32) -> u16 {
        match self {
            View::Short(units) => units[at as usize],
            View::Latin1(bytes) => bytes[at as usize].into(),
            View::Units(units) => units[at as usize],
            View::Flat(r, start) => {
                let flat = mem.get(*r);
                let unit = if flat.wide != 0 {
                    flat.units.get(mem, start + at)
                } else {
                    flat.latin1.get(mem, start + at).map(u16::from)
                };
                unit.expect("a unit inside the text")
            }
        }
    }
}

fn read_pieces(store: &Store, mem: &Mem, whole: Piece, into: &mut [u16]) {
    let mut left = vec![whole];
    let mut at = 0;
    while let Some(piece) = left.pop() {
        if let Some((one, two)) = piece.apart(store, mem) {
            left.extend(two);
            left.push(one);
            continue;
        }
        let end = at + piece.len as usize;
        own_units(store, mem, piece, &mut into[at..end]);
        at = end;
    }
}

/// The pieces of `piece`, a piece of `left` with `right` behind it, that may hold a run, each with where it begins: as in
/// [`halves`], and an empty part that stands in it or at its end. An empty piece where the two meet lies in the one that
/// has a part, the left of two, and in both where they are empty.
fn with_runs(
    store: &Store,
    mem: &Mem,
    piece: Piece,
    (left, right): (Value, Value),
) -> [Option<(Piece, u32)>; 2] {
    let Piece { start, len, .. } = piece;
    let end = start + len;
    let ((first, some), (second, other)) = (head(store, mem, left), head(store, mem, right));
    let (some, other) = (some & PARTS != 0, other & PARTS != 0);
    let (in_left, in_right) = if len == 0 {
        let in_left = start < first || start == first && some;
        (in_left, !in_left || second == 0 && first == 0)
    } else {
        (
            start < first || start == 0 && first == 0,
            end > first || end == first && second == 0,
        )
    };
    let one = Piece {
        of: left,
        start,
        len: end.min(first).saturating_sub(start),
    };
    let two = Piece {
        of: right,
        start: start.saturating_sub(first),
        len: len - one.len,
    };
    [
        (in_left && some).then_some((one, 0)),
        (in_right && other).then_some((two, one.len)),
    ]
}

/// Where the units from `start` on, `len` of them, came from an unknown, in order; every other unit is known. A run without
/// units says where some would be that another text of the unknown has.
///
/// Residual: the walk is one step, however many pieces the text has. The solver's own work on a path rests like any
/// other once it has a driver; until then a text of a million joins with a part in it is walked in one go.
#[track_caller]
pub fn runs(store: &Store, mem: &Mem, v: Value, start: u32, len: u32) -> Vec<Run> {
    let mut left = vec![(Piece { of: v, start, len }, 0)];
    let mut runs = Vec::new();
    while let Some((piece, at)) = left.pop() {
        if head(store, mem, piece.of).1 & PARTS == 0 {
            continue;
        }
        if let Form::Laid(_, pieces) = form(mem, piece.of) {
            // The flat text says nothing of parts; the pieces it was laid from do, as a join of the same length.
            let pieces = pieces
                .as_handle::<{ tag::STATE }, Pieces>()
                .expect("a join with a part keeps its pieces");
            let both = (mem.get(pieces).left, mem.get(pieces).right);
            let halves = with_runs(store, mem, piece, both).into_iter().rev();
            left.extend(halves.flatten().map(|(half, by)| (half, at + by)));
        } else if let Form::Join(one, two) = form(mem, piece.of) {
            let halves = with_runs(store, mem, piece, (one, two)).into_iter().rev();
            left.extend(halves.flatten().map(|(half, by)| (half, at + by)));
        } else if let Form::Decoded(r) = form(mem, piece.of) {
            // Which unit is spelled by which the other text says, and a run of some names all.
            let decoded = mem.get(r);
            runs.push(Run {
                at,
                len: piece.len,
                of: decoded.of,
                from: 0,
                from_len: self::len(store, mem, decoded.from),
                made: true,
            });
        } else if let Form::Part(r) = form(mem, piece.of) {
            let part = mem.get(r);
            if let Some(of) = parted(store, mem, piece.of) {
                left.push((Piece { of, ..piece }, at));
                continue;
            }
            let made = part.made != 0;
            // Of units that were made, which one came from which is not known, so a run of some names all.
            let (from, from_len) = if made {
                (part.start, part.from_len)
            } else {
                (part.start + piece.start, piece.len)
            };
            runs.push(Run {
                at,
                len: piece.len,
                of: part.of,
                from,
                from_len,
                made,
            });
        } else if let Some((one, _)) = piece.apart(store, mem) {
            left.push((one, at));
        }
    }
    runs
}

/// Of a cut that does not say between which places it was made, such as one of a parser: the text, and the unit it begins at.
pub fn cut_by_hand(store: &Store, mem: &Mem, v: Value) -> Option<(Value, u32)> {
    if window(store, mem, v)?.is_some() {
        return None;
    }
    match form(mem, v) {
        Form::Cut { of, start } => Some((of, start)),
        _ => None,
    }
}

/// Whether a text says between which places it was cut, the same in every text, or is no cut of an unknown's.
pub fn says_places(store: &Store, mem: &Mem, v: Value) -> bool {
    let is_group = |r: Ref<Window>| matches!(mem.get(r).cutting(), Cutting::Group(_));
    window(store, mem, v).is_none_or(|of| of.is_some_and(|r| !is_group(r)))
}

/// What a cut of an unknown's text says of how it was made, or `None` where the text is no such cut.
fn window(store: &Store, mem: &Mem, v: Value) -> Option<Option<Ref<Window>>> {
    if head(store, mem, v).1 & PARTS == 0 {
        return None;
    }
    let Form::Cut { .. } = form(mem, v) else {
        return None;
    };
    let r: Ref<Cut> = v.as_handle::<{ tag::TEXT }, _>().expect("a text");
    Some(mem.get(r).window.some())
}

/// What a text was made of last.
pub enum Made {
    /// No unknown has a part in it.
    Known,
    /// The whole text of an unknown.
    Of(Ref<Unknown>),
    /// Units made of an unknown's, or some of its whole text's.
    Other(Ref<Unknown>),
    Join(Value, Value),
    Cut(Value, Cutting),
    /// What the text is read as.
    Decoded(Value, Reading),
}

#[track_caller]
pub fn pieces(store: &Store, mem: &Mem, v: Value) -> Made {
    let mut v = v;
    while let Some(units) = parted(store, mem, v) {
        v = units;
    }
    if head(store, mem, v).1 & PARTS == 0 {
        return Made::Known;
    }
    match form(mem, v) {
        Form::Name(_) | Form::Leaf(_) | Form::Flat(_) => unreachable!("a row has no part"),
        Form::Part(r) => {
            let part = mem.get(r);
            if part.made != 0 || part.start != 0 {
                Made::Other(part.of)
            } else {
                Made::Of(part.of)
            }
        }
        Form::Join(left, right) => Made::Join(left, right),
        Form::Decoded(r) => {
            let of = mem.get(r);
            Made::Decoded(of.from, Reading::ALL[usize::from(of.reading)])
        }
        Form::Laid(_, pieces) => {
            let pieces = pieces
                .as_handle::<{ tag::STATE }, Pieces>()
                .expect("a join with a part keeps its pieces");
            Made::Join(mem.get(pieces).left, mem.get(pieces).right)
        }
        Form::Cut { of, start } => {
            let r: Ref<Cut> = v.as_handle::<{ tag::TEXT }, _>().expect("a text");
            let cut = mem.get(r);
            if let Some(window) = cut.window.some().map(|r| mem.get(r)) {
                return Made::Cut(window.from, window.cutting());
            }
            // Where nobody said how it was counted, from the start, and to the end if that is where it ends.
            let to = if start + cut.len == len(store, mem, of) {
                Bound::End(0)
            } else {
                Bound::Start(start + cut.len)
            };
            Made::Cut(
                of,
                Cutting::Places(Places::between(Bound::Start(start), to)),
            )
        }
    }
}

/// All units of a text, in the thread's own memory.
#[track_caller]
pub fn units(store: &Store, mem: &Mem, v: Value) -> Vec<u16> {
    let mut units = vec![0; len(store, mem, v) as usize];
    read(store, mem, v, 0, &mut units);
    units
}

/// The text of one unit that the text has.
pub fn unit_text(store: &Store, mem: &mut Mem, v: Value, index: u32) -> Value {
    cut(store, mem, v, index, 1)
}

/// The whole text, for the store and for output.
#[track_caller]
pub fn whole(store: &Store, mem: &Mem, v: Value) -> Text {
    if let Form::Name(name) = form(mem, v) {
        return store.text(name).clone();
    }
    let len = len(store, mem, v) as usize;
    if len > PIECE {
        return Text::from_units(&units(store, mem, v));
    }
    let mut units = [0; PIECE];
    read(store, mem, v, 0, &mut units[..len]);
    Text::from_units(&units[..len])
}

/// The array index that a text is.
#[track_caller]
pub fn index(store: &Store, mem: &Mem, v: Value) -> Option<u32> {
    let len = len(store, mem, v) as usize;
    if len > LONGEST_INDEX {
        return None;
    }
    let mut units = [0; LONGEST_INDEX];
    read(store, mem, v, 0, &mut units[..len]);
    index_of(len, units[..len].iter().copied())
}

/// The store's name of the whole text.
#[track_caller]
pub fn name(store: &Store, mem: &Mem, v: Value) -> Name {
    if let Form::Name(name) = form(mem, v) {
        return name;
    }
    let len = len(store, mem, v) as usize;
    if len > PIECE {
        return store.intern(whole(store, mem, v));
    }
    let mut units = [0; PIECE];
    read(store, mem, v, 0, &mut units[..len]);
    store.name_of(&units[..len])
}

record! {
    /// The state of a machine that lays a text flat: what was written so far and the pieces still to be written, three
    /// values each, the first last.
    pub struct Laying = 13 {
        gap: u16,
        gap2: u32,
        left: List,
        to: Ref<Flat>,
    }
}

/// The join that has to be laid flat before a unit of `v` is found by its index: `v` or what it is cut from, if that is
/// long and in pieces.
#[track_caller]
pub fn in_pieces(store: &Store, mem: &Mem, v: Value) -> Option<Value> {
    let mut v = v;
    loop {
        v = match form(mem, v) {
            // One is of another where a text of an unknown was cut and is an unknown's again.
            Form::Cut { of, .. } => of,
            Form::Part(r) => mem.get(r).units,
            Form::Decoded(r) => mem.get(r).units,
            Form::Join(..) => return (len(store, mem, v) as usize > PIECE).then_some(v),
            _ => return None,
        };
    }
}

/// Begins to lay the join `v` flat.
pub fn lay(store: &Store, mem: &mut Mem, v: Value) -> Ref<Laying> {
    let (len, marks) = head(store, mem, v);
    let (to, flat) = mem.make::<Flat>(0);
    (flat.wide, flat.len) = (u16::from(marks & WIDE != 0), len);
    if marks & WIDE != 0 {
        let units = List::with_room(mem, len);
        mem.edit(to).units = units;
    } else {
        let latin1 = List::with_room(mem, len);
        mem.edit(to).latin1 = latin1;
    }
    let mut left = List::default();
    for value in [Value::int(len as i32), Value::int(0), v] {
        left = left.push(mem, value);
    }
    let (r, laying) = mem.make::<Laying>(0);
    (laying.left, laying.to) = (left, to);
    r
}

/// Writes the next piece, at most `PIECE` units. Returns how many, or none once the whole is written, which then stands
/// in the join.
pub fn lay_next(store: &Store, mem: &mut Mem, join: Value, r: Ref<Laying>) -> Option<u32> {
    let mut left = std::mem::take(&mut mem.edit(r).left);
    let to = mem.get(r).to;
    let Some(last) = left.len().checked_sub(3) else {
        let join: Ref<Join> = join
            .as_handle::<{ tag::TEXT }, _>()
            .expect("a join is laid flat");
        let (left, right) = (mem.get(join).left, mem.get(join).right);
        let mut kept = Value::HOLE;
        if mem.get(join).marks & PARTS != 0 {
            let (r, pieces) = mem.make::<Pieces>(0);
            (pieces.left, pieces.right) = (left, right);
            kept = Value::handle::<{ tag::STATE }, _>(r);
        }
        let join = mem.edit(join);
        (join.left, join.right) = (handle(to), kept);
        return None;
    };
    let number = |mem: &Mem, i| {
        left.get(mem, last + i)
            .and_then(Value::as_int)
            .expect("a piece is three values") as u32
    };
    let piece = Piece {
        len: number(mem, 0),
        start: number(mem, 1),
        of: left.get(mem, last + 2).expect("a piece is three values"),
    };
    left = left.cut(mem, last);
    let (next, done) = match piece.apart(store, mem) {
        Some((one, two)) => ([two, Some(one)], 0),
        None => {
            let done = piece.len.min(PIECE as u32);
            let rest = Piece {
                start: piece.start + done,
                len: piece.len - done,
                ..piece
            };
            let mut units = [0; PIECE];
            own_units(store, mem, piece, &mut units[..done as usize]);
            for unit in units.into_iter().take(done as usize) {
                if mem.get(to).wide != 0 {
                    let units = std::mem::take(&mut mem.edit(to).units).push(mem, unit);
                    mem.edit(to).units = units;
                } else {
                    let latin1 = std::mem::take(&mut mem.edit(to).latin1);
                    let latin1 = latin1.push(mem, unit as u8);
                    mem.edit(to).latin1 = latin1;
                }
            }
            ([(rest.len > 0).then_some(rest), None], done)
        }
    };
    for piece in next.into_iter().flatten() {
        for value in [
            Value::int(piece.len as i32),
            Value::int(piece.start as i32),
            piece.of,
        ] {
            left = left.push(mem, value);
        }
    }
    mem.edit(r).left = left;
    Some(done.max(1))
}
