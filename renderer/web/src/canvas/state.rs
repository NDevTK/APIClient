//! HTML §4.12.5.1.1 The canvas state: one is a list of values that nobody changes once something was drawn with it or it was saved.

use super::print::Print;
use super::{Context, early, known, number_of, style};
use crate::given::{Given, GivenText};
use crate::member::{Act, Built};
use raster::mode::Mode;
use renderer_content::store::Name;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::machine::{Next, Step};
use renderer_js::object::Row;
use renderer_js::store::Store;
use renderer_js::text;

/// What stands in which cell.
pub mod cell {
    /// The transform, in six cells from `a` to `f`.
    pub const MATRIX: u32 = 0;
    pub const ALPHA: u32 = 6;
    pub const MODE: u32 = 7;
    pub const IS_SMOOTH: u32 = 8;
    pub const QUALITY: u32 = 9;
    /// The colour as it is read back, or a gradient or a pattern, and the colour as a number of its four bytes.
    pub const FILL: u32 = 10;
    pub const FILL_COLOR: u32 = 11;
    pub const STROKE: u32 = 12;
    pub const STROKE_COLOR: u32 = 13;
    pub const SHADOW: u32 = 14;
    pub const SHADOW_COLOR: u32 = 15;
    pub const BLUR: u32 = 16;
    pub const SHADOW_X: u32 = 17;
    pub const SHADOW_Y: u32 = 18;
    pub const WIDTH: u32 = 19;
    pub const CAP: u32 = 20;
    pub const JOIN: u32 = 21;
    pub const LIMIT: u32 = 22;
    /// A `Row` of lengths, or a hole for a whole line.
    pub const DASH: u32 = 23;
    pub const DASH_SHIFT: u32 = 24;
    pub const FONT: u32 = 25;
    pub const ALIGN: u32 = 26;
    pub const BASELINE: u32 = 27;
    pub const DIRECTION: u32 = 28;
    pub const LETTER: u32 = 29;
    pub const WORD: u32 = 30;
    pub const KERNING: u32 = 31;
    pub const STRETCH: u32 = 32;
    pub const CAPS: u32 = 33;
    pub const RENDERING: u32 = 34;
    pub const LANG: u32 = 35;
    /// What was cut away: see `acts::Clip`, or a hole.
    pub const CLIP: u32 = 36;
    pub const COUNT: u32 = 37;
}

/// "The default state".
pub fn new(store: &Store, mem: &mut Mem) -> Ref<Row> {
    let word = |text: &str| Value::name(store.name(text).0);
    let mut cells = vec![Value::int(0); cell::COUNT as usize];
    let mut put = |at: u32, v: Value| cells[at as usize] = v;
    for (at, v) in [1, 0, 0, 1, 0, 0].into_iter().enumerate() {
        put(cell::MATRIX + at as u32, Value::int(v));
    }
    let black = Value::number(f64::from(0x0000_00FF_u32));
    for (at, v) in [
        (cell::ALPHA, Value::int(1)),
        (cell::MODE, word("source-over")),
        (cell::IS_SMOOTH, Value::TRUE),
        (cell::QUALITY, word("low")),
        (cell::FILL, word("#000000")),
        (cell::FILL_COLOR, black),
        (cell::STROKE, word("#000000")),
        (cell::STROKE_COLOR, black),
        (cell::SHADOW, word("rgba(0, 0, 0, 0)")),
        (cell::WIDTH, Value::int(1)),
        (cell::CAP, word("butt")),
        (cell::JOIN, word("miter")),
        (cell::LIMIT, Value::int(10)),
        (cell::DASH, Value::HOLE),
        (cell::FONT, word("10px sans-serif")),
        (cell::ALIGN, word("start")),
        (cell::BASELINE, word("alphabetic")),
        (cell::DIRECTION, word("inherit")),
        (cell::LETTER, word("0px")),
        (cell::WORD, word("0px")),
        (cell::KERNING, word("auto")),
        (cell::STRETCH, word("normal")),
        (cell::CAPS, word("normal")),
        (cell::RENDERING, word("auto")),
        (cell::LANG, word("inherit")),
        (cell::CLIP, Value::HOLE),
    ] {
        put(at, v);
    }
    let cells = List::default().extend(mem, cells);
    Row::of(mem, cells)
}

pub fn get(mem: &Mem, state: Ref<Row>, at: u32) -> Value {
    let v = mem.get(state).cells.get(mem, at);
    v.expect("a state has each of its cells")
}

pub fn number(mem: &Mem, state: Ref<Row>, at: u32) -> f64 {
    number_of(get(mem, state, at))
}

/// Another state that is the same.
pub fn copied(mem: &mut Mem, state: Ref<Row>) -> Ref<Row> {
    let cells: Vec<Value> = mem.get(state).cells.iter(mem).collect();
    let cells = List::default().extend(mem, cells);
    Row::of(mem, cells)
}

/// Changes the state that the context has now, a copy of it where something else goes by it as it was.
pub fn set(mem: &mut Mem, r: Ref<Context>, at: u32, v: Value) {
    let of = mem.get(r);
    let mut state = of.state;
    if of.is_held != 0 {
        state = copied(mem, state);
        let of = mem.edit(r);
        (of.state, of.is_held) = (state, 0);
    }
    mem.get(state).cells.set(mem, at, v);
}

/// The state as it is now, which stays so, with its print.
pub fn held(store: &Store, mem: &mut Mem, r: Ref<Context>) -> (Ref<Row>, Value) {
    let of = mem.get(r);
    let state = of.state;
    if of.is_held != 0 {
        return (state, of.state_print);
    }
    let mut print = Print::default();
    for (at, v) in mem.get(state).cells.iter(mem).enumerate() {
        let is_ink = matches!(at as u32, cell::FILL | cell::STROKE);
        match v.as_number() {
            Some(v) => print.word(v.to_bits()),
            // An act says itself what it is drawn with, which a gradient may change behind it.
            None if is_ink => {}
            None if text::is_text(v) => print.text(&text::units(store, mem, v)),
            None if v == Value::TRUE => print.word(1),
            None if v == Value::FALSE || v == Value::HOLE => print.word(2),
            // The first cell of a clip is its print, and dashes are numbers.
            None => {
                let cells = *mem.get(Row::at(v)).cells;
                let count = if at as u32 == cell::CLIP {
                    1
                } else {
                    cells.len()
                };
                for v in cells.iter(mem).take(count as usize) {
                    print.word(number_of(v).to_bits());
                }
            }
        }
    }
    let print = print.value();
    let of = mem.edit(r);
    (of.is_held, of.state_print) = (1, print);
    (state, print)
}

fn context(call: &Call<'_, '_>) -> Ref<Context> {
    super::context(call.mem, call.this_node())
}

fn read<const AT: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let r = context(call);
    Ok(get(call.mem, call.mem.get(r).state, AT))
}

/// Takes a number where `takes` says so, and any other for nothing.
fn write_number<const AT: u32>(
    call: &mut Call<'_, '_>,
    takes: fn(f64) -> bool,
) -> Result<Value, Stop> {
    let v = call.given(0);
    let v = call.known(v)?;
    if takes(number_of(v)) {
        set(call.mem, context(call), AT, v);
    }
    Ok(Value::UNDEFINED)
}

/// A word of an enumeration, or true or false. No other is given.
fn write<const AT: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let v = call.given(0);
    let v = call.known(v)?;
    let v = match v.as_name().is_none() && text::is_text(v) {
        true => Value::name(call.name_of(0).0),
        false => v,
    };
    set(call.mem, context(call), AT, v);
    Ok(Value::UNDEFINED)
}

macro_rules! number {
    ($name:literal, $at:expr, $takes:expr) => {
        crate::member::attribute($name, read::<{ $at }>, |call| {
            write_number::<{ $at }>(call, $takes)
        })
    };
}

macro_rules! word {
    ($name:literal, $at:expr) => {
        crate::member::attribute($name, read::<{ $at }>, write::<{ $at }>)
    };
}

fn is_positive(v: f64) -> bool {
    v > 0.0 && v.is_finite()
}

fn is_length(v: f64) -> bool {
    v >= 0.0 && v.is_finite()
}

fn set_mode(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let v = call.given(0);
    let v = call.known(v)?;
    let store = call.interpreter.store;
    let name = text::whole(store, call.mem, v).to_string();
    if name == "copy" || Mode::named(&name).is_some() {
        let name = Value::name(store.name(&name).0);
        set(call.mem, context(call), cell::MODE, name);
    }
    Ok(Value::UNDEFINED)
}

/// `letterSpacing` and `wordSpacing`: a length with its unit, no calculation.
fn set_spacing<const AT: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    const UNITS: [&str; 15] = [
        "px", "em", "ex", "rem", "ch", "cm", "mm", "q", "in", "pt", "pc", "vw", "vh", "ic", "lh",
    ];
    let v = call.given(0);
    let v = call.known(v)?;
    let written = text::whole(call.store(), call.mem, v).to_string();
    let low = written.trim().to_ascii_lowercase();
    let number = |unit: &&str| {
        let number = low.strip_suffix(*unit)?;
        let is_number = !number.is_empty() && !number.ends_with(char::is_alphabetic);
        number.parse::<f64>().ok().filter(|_| is_number)
    };
    if UNITS.iter().any(|unit| number(unit).is_some()) {
        let v = Value::name(call.store().name(&low).0);
        set(call.mem, context(call), AT, v);
    }
    Ok(Value::UNDEFINED)
}

fn set_dash(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let given = *s.mem.get(Row::at(s.given(0))).cells;
    let given: Vec<Value> = given.iter(s.mem).collect();
    let mut lengths = Vec::with_capacity(given.len());
    for v in given {
        let v = known(s, v)?;
        if !is_length(number_of(v)) {
            return Ok(Value::UNDEFINED);
        }
        lengths.push(v);
    }
    if !lengths.len().is_multiple_of(2) {
        lengths.extend_from_within(..);
    }
    let r = super::this(s);
    let lengths = match lengths.is_empty() {
        true => Value::HOLE,
        false => {
            let cells = List::default().extend(s.mem, lengths);
            Row::value(Row::of(s.mem, cells))
        }
    };
    set(s.mem, r, cell::DASH, lengths);
    Ok(Value::UNDEFINED)
}

fn dash(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let r = context(call);
    let of = get(call.mem, call.mem.get(r).state, cell::DASH);
    let lengths: Vec<Value> = match of {
        Value::HOLE => Vec::new(),
        of => call.mem.get(Row::at(of)).cells.iter(call.mem).collect(),
    };
    let lengths = List::default().extend(call.mem, lengths);
    Ok(call.interpreter.array(call.mem, lengths))
}

fn set_lang(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let v = Value::name(call.name_of(0).0);
    set(call.mem, context(call), cell::LANG, v);
    Ok(Value::UNDEFINED)
}

pub fn is_word(mem: &Mem, state: Ref<Row>, at: u32, store: &Store, word: &str) -> bool {
    get(mem, state, at) == Value::name(store.name(word).0)
}

pub fn text_of(store: &Store, mem: &Mem, state: Ref<Row>, at: u32) -> String {
    let name = get(mem, state, at).as_name().expect("a word of the state");
    store.text(Name(name)).to_string()
}

const fn by_steps(
    name: &'static str,
    get: fn(&mut Call<'_, '_>) -> Result<Value, Stop>,
    set: fn(&mut Step<'_, '_>) -> Next,
) -> Built {
    Built {
        name,
        does: Act::Now(get),
        sets: Some(Act::Steps(0, set)),
    }
}

pub const MEMBERS: &[Built] = &[
    number!("globalAlpha", cell::ALPHA, |v| (0.0..=1.0).contains(&v)),
    crate::member::attribute("globalCompositeOperation", read::<{ cell::MODE }>, set_mode),
    word!("imageSmoothingEnabled", cell::IS_SMOOTH),
    word!("imageSmoothingQuality", cell::QUALITY),
    number!("shadowOffsetX", cell::SHADOW_X, f64::is_finite),
    number!("shadowOffsetY", cell::SHADOW_Y, f64::is_finite),
    number!("shadowBlur", cell::BLUR, is_length),
    number!("lineWidth", cell::WIDTH, is_positive),
    word!("lineCap", cell::CAP),
    word!("lineJoin", cell::JOIN),
    number!("miterLimit", cell::LIMIT, is_positive),
    number!("lineDashOffset", cell::DASH_SHIFT, f64::is_finite),
    super::steps("setLineDash", |s| early(set_dash(s))),
    crate::member::does("getLineDash", dash),
    word!("textAlign", cell::ALIGN),
    word!("textBaseline", cell::BASELINE),
    word!("direction", cell::DIRECTION),
    word!("fontKerning", cell::KERNING),
    word!("fontStretch", cell::STRETCH),
    word!("fontVariantCaps", cell::CAPS),
    word!("textRendering", cell::RENDERING),
    crate::member::attribute("lang", read::<{ cell::LANG }>, set_lang),
    crate::member::attribute(
        "letterSpacing",
        read::<{ cell::LETTER }>,
        set_spacing::<{ cell::LETTER }>,
    ),
    crate::member::attribute(
        "wordSpacing",
        read::<{ cell::WORD }>,
        set_spacing::<{ cell::WORD }>,
    ),
    by_steps("fillStyle", read::<{ cell::FILL }>, |s| {
        early(style::set_ink(s, cell::FILL))
    }),
    by_steps("strokeStyle", read::<{ cell::STROKE }>, |s| {
        early(style::set_ink(s, cell::STROKE))
    }),
    by_steps("shadowColor", read::<{ cell::SHADOW }>, |s| {
        early(style::set_ink(s, cell::SHADOW))
    }),
    by_steps("font", read::<{ cell::FONT }>, |s| {
        early(style::set_font(s))
    }),
];
