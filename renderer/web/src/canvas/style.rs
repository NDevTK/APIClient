//! HTML §4.12.5.1.10 Fill and stroke styles, and the colours and fonts of a context, which CSS reads.
//!
//! Residual. Not covered: a colour with more digits than a byte has, as `oklch()` gives one: it is drawn as the nearest one in bytes. The
//! next diff builds: colours of single floats in the state, as `raster::gradient` has them. Absence shows as: a gradient between two such
//! that is off by one of 255.
//!
//! Residual. Not covered: that a gradient with a colour that is not of an old form goes through Oklab. The next diff builds: the steps that
//! `renderer_paint::gradient` lacks as well, in `raster`. Absence shows as: `color-mix()` in a stop, and darker colours between two.

use super::matrix::plane;
use super::picture::{self, Given as Drawable};
use super::print::{Print, print_of};
use super::state::{self, cell};
use super::{early, known, number_of, numbers};
use crate::given::Given;
use crate::member::Built;
use crate::state::States;
use crate::tree::is_connected;
use crate::{boxes, exception, fonts, platform, sheets};
use renderer_base::Text;
use renderer_css::block::{self, Of};
use renderer_css::style::Style;
use renderer_css::value::Item;
use renderer_css::{color, color_space, numeric, value_text};
use renderer_dom::Node;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Next, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;
use std::sync::Arc;

/// The first cells of a gradient's `Row`, which is another once it has another stop: its print, a `Kind`, and six numbers. Behind them
/// come the stops by their places, each with its colour as a number.
pub mod gradient {
    pub const KIND: u32 = 1;
    pub const NUMBERS: u32 = 2;
    pub const STOPS: u32 = 8;
    pub const LINEAR: i32 = 0;
    pub const RADIAL: i32 = 1;
    pub const CONIC: i32 = 2;
    /// A pattern, whose cells are the next ones.
    pub const PATTERN: i32 = 3;
}

/// Those of a pattern: its print, `gradient::PATTERN`, the picture, whether it goes on along each axis, and its transform.
pub mod pattern {
    pub const PICTURE: u32 = 2;
    pub const REPEATS: u32 = 3;
    pub const MATRIX: u32 = 5;
}

pub fn packed(color: [u8; 4]) -> Value {
    Value::number(u32::from_be_bytes(color).into())
}

/// A colour as a context gives it back: HTML §4.12.5.1.10 "serialization of a color".
fn written(color: [u8; 4]) -> String {
    let [r, g, b, a] = color;
    if a == 255 {
        return format!("#{r:02x}{g:02x}{b:02x}");
    }
    let mut text = String::new();
    color::write(color, &mut text);
    text
}

/// The style that a child of the canvas would have with these declarations, as Blink reads what goes by the element.
pub fn style_of(
    s: &mut Step<'_, '_>,
    element: Ref<Node>,
    declarations: &str,
) -> Result<Arc<Style>, Next> {
    let element = is_connected(s.mem, element).then_some(element);
    if element.is_some() {
        boxes::styles_ready(s)?;
    }
    Ok(alone(s.interpreter, s.mem, element, declarations))
}

/// The style of declarations alone. Without an element around it a font is relative to that of a new context.
pub fn alone(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    element: Option<Ref<Node>>,
    declarations: &str,
) -> Arc<Style> {
    let styled = sheets::styled(interpreter, mem);
    let store = interpreter.store;
    let text = Text::from(declarations);
    match element {
        Some(_) => styled.within(States { store, mem }, element, text),
        None => styled.nested(store, [Text::from("font:10px sans-serif"), text]),
    }
}

/// The colour that a text says, as it is read back and in bytes: none for a text that is none.
fn parsed(s: &mut Step<'_, '_>, v: Value) -> Result<Option<(String, [u8; 4])>, Next> {
    let v = known(s, v)?;
    let store = s.interpreter.store;
    let given = text::whole(store, s.mem, v).to_string();
    if let Some(color) = color::known(&given) {
        return Ok(Some((written(color), color)));
    }
    let Some(color) = fonts::property(store, "color", &given) else {
        return Ok(None);
    };
    // BaseRenderingContext2D::GetCurrentColor: what the style attribute of a canvas in a document says, and black without.
    let element = super::element(s).filter(|element| is_connected(s.mem, *element));
    let states = States { store, mem: s.mem };
    let own = element.and_then(|element| states.value(element, "style"));
    let own = own.map(|own| text::whole(store, s.mem, own));
    let own = own.and_then(|own| {
        let block = block::read(store, &own, false);
        let name: Vec<u16> = "color".encode_utf16().collect();
        let of = Of::named(store, &name).expect("a property");
        let color = String::from_utf16_lossy(&block.text(store, of));
        (!color.is_empty()).then_some(color)
    });
    let own = own.unwrap_or("#000".to_owned());
    let own = Text::from(format!("color:{own}").as_str());
    let declared = Text::from(format!("color:{color}").as_str());
    let styled = sheets::styled(s.interpreter, s.mem);
    let style = styled.nested(store, [own, declared]);
    let color = style.named("color");
    let (items, values) = (color.items(), color.values());
    let Some(bytes) = color_space::bytes(items, values) else {
        boxes::missed(s.interpreter, "a canvas's colour of the system");
        return Ok(None);
    };
    let text = match items {
        [Item::Color(color)] => written(*color),
        _ => String::from_utf16_lossy(&value_text::write(store, values, items)),
    };
    Ok(Some((text, bytes)))
}

/// Sets the cell of a colour and the one behind it: an object that is no gradient and no pattern is a text by now.
pub fn set_ink(s: &mut Step<'_, '_>, at: u32) -> Result<Value, Next> {
    let given = s.given(0);
    let r = super::this(s);
    if given.as_object().is_some() {
        state::set(s.mem, r, at, given);
        return Ok(Value::UNDEFINED);
    }
    if let Some((text, color)) = parsed(s, given)? {
        let text = Value::name(s.interpreter.store.name(&text).0);
        state::set(s.mem, r, at, text);
        state::set(s.mem, r, at + 1, packed(color));
    }
    Ok(Value::UNDEFINED)
}

/// `font`: §4.12.5.1.4 Text styles. What was given is kept as Chrome writes it back.
pub fn set_font(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let v = s.given(0);
    let v = known(s, v)?;
    let store = s.interpreter.store;
    let given = text::whole(store, s.mem, v).to_string();
    let Some(font) = fonts::property(store, "font", &given) else {
        return Ok(Value::UNDEFINED);
    };
    let font = format!("font:{font}");
    let style = match super::element(s) {
        Some(element) => style_of(s, element, &font)?,
        None => alone(s.interpreter, s.mem, None, &font),
    };
    let stretch = style
        .named("font-stretch")
        .number()
        .map_or(100.0, |of| of.0);
    const STEPS: [(f64, &str); 9] = [
        (50.0, "ultra-condensed"),
        (62.5, "extra-condensed"),
        (75.0, "condensed"),
        (87.5, "semi-condensed"),
        (100.0, "normal"),
        (112.5, "semi-expanded"),
        (125.0, "expanded"),
        (150.0, "extra-expanded"),
        (200.0, "ultra-expanded"),
    ];
    let stretch = STEPS.iter().find(|step| stretch <= step.0);
    let stretch = stretch.map_or("normal", |step| step.1);
    let text = Value::name(store.name(&font_text(store, &style)).0);
    let r = super::this(s);
    state::set(s.mem, r, cell::FONT, text);
    let stretch = Value::name(store.name(stretch).0);
    state::set(s.mem, r, cell::STRETCH, stretch);
    Ok(Value::UNDEFINED)
}

fn font_text(store: &Store, style: &Style) -> String {
    let word = |name: &str| {
        let value = style.named(name);
        let text = value_text::write(store, value.values(), value.items());
        String::from_utf16_lossy(&text)
    };
    let mut all = Vec::new();
    for name in ["font-style", "font-weight", "font-variant-caps"] {
        let word = match (name, word(name).as_str()) {
            (_, "normal" | "400") => continue,
            ("font-weight", "700") => "bold".to_owned(),
            (_, word) => word.to_owned(),
        };
        all.push(word);
    }
    let size = style.named("font-size").number().map_or(0.0, |of| of.0);
    let mut written = String::new();
    numeric::write(size, &mut written);
    all.push(format!("{written}px"));
    all.push(word("font-family"));
    all.join(" ")
}

/// A `Row` with its print before what is given.
pub fn printed(mem: &mut Mem, mut print: Print, cells: Vec<Value>) -> Value {
    for v in &cells {
        match v.as_number() {
            Some(v) => print.word(v.to_bits()),
            None if *v == Value::TRUE => print.word(1),
            None => print.word(0),
        }
    }
    let all = [print.value()].into_iter().chain(cells);
    let all = List::default().extend(mem, all);
    Row::value(Row::of(mem, all))
}

/// The print that the first cell of a `Row` is.
pub fn print_at(mem: &Mem, v: Value) -> u64 {
    let first = mem.get(Row::at(v)).cells.get(mem, 0);
    print_of(first.expect("it begins with its print"))
}

fn refused(s: &mut Step<'_, '_>, why: &str) -> Next {
    exception::next(s, "IndexSizeError", why)
}

fn make_gradient(s: &mut Step<'_, '_>, kind: i32, mut given: [f64; 6]) -> Result<Value, Next> {
    if given.iter().any(|v| !v.is_finite()) {
        return Err(super::type_error(
            s,
            "The provided double value is non-finite.",
        ));
    }
    given = given.map(|v| f64::from(v as f32));
    let cells = [Value::int(kind)]
        .into_iter()
        .chain(given.map(Value::number));
    let state = printed(s.mem, Print::default(), cells.collect());
    let r = platform::make(s.interpreter, s.mem, Home::CanvasGradient, state);
    Ok(Value::object(r))
}

fn linear(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let [x0, y0, x1, y1] = numbers(s, 0)?;
    make_gradient(s, gradient::LINEAR, [x0, y0, x1, y1, 0.0, 0.0])
}

fn radial(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let given: [f64; 6] = numbers(s, 0)?;
    for (radius, which) in [(given[2], "r0"), (given[5], "r1")] {
        if radius < 0.0 {
            return Err(refused(s, &format!("The {which} provided is less than 0.")));
        }
    }
    make_gradient(s, gradient::RADIAL, given)
}

fn conic(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let [angle, x, y] = numbers(s, 0)?;
    make_gradient(s, gradient::CONIC, [angle, x, y, 0.0, 0.0, 0.0])
}

/// "When the addColorStop(offset, color) method is invoked": behind those at the same place.
fn add_stop(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let [offset] = numbers(s, 0)?;
    if !(0.0..=1.0).contains(&offset) {
        let why = format!("The provided value ({offset}) is outside the range (0.0, 1.0).");
        return Err(refused(s, &why));
    }
    let v = s.given(1);
    let color = match parsed(s, v)? {
        Some((_, color)) => color,
        None => {
            let given = known(s, v)?;
            let given = text::whole(s.interpreter.store, s.mem, given).to_string();
            let why = format!("The value provided ('{given}') could not be parsed as a color.");
            return Err(exception::next(s, "SyntaxError", &why));
        }
    };
    let this = s.object(B);
    let state = platform::state(s.mem, this);
    let cells = *s.mem.get(Row::at(state)).cells;
    let mut cells: Vec<Value> = cells.iter(s.mem).skip(1).collect();
    s.work.charge(cells.len() as u64);
    let first = gradient::STOPS as usize - 1;
    let offset = f64::from(offset as f32);
    let stops = cells[first..].chunks(2);
    let before = stops.take_while(|stop| number_of(stop[0]) <= offset);
    let at = first + 2 * before.count();
    cells.splice(at..at, [Value::number(offset), packed(color)]);
    let state = printed(s.mem, Print::default(), cells);
    platform::set(s.mem, this, Home::CanvasGradient, state);
    Ok(Value::UNDEFINED)
}

fn create_pattern(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let v = s.given(1);
    let v = known(s, v)?;
    let how = text::whole(s.interpreter.store, s.mem, v).to_string();
    let repeats = match how.as_str() {
        "" | "repeat" => [true, true],
        "repeat-x" => [true, false],
        "repeat-y" => [false, true],
        "no-repeat" => [false, false],
        _ => {
            let why = format!(
                "The provided type ('{how}') is not one of 'repeat', 'no-repeat', 'repeat-x', or 'repeat-y'."
            );
            return Err(exception::next(s, "SyntaxError", &why));
        }
    };
    let of = match picture::given(s, 0)? {
        Drawable::Picture(of) => of,
        Drawable::Nothing => return Ok(Value::NULL),
    };
    let same = [1, 0, 0, 1, 0, 0].map(Value::int);
    let state = made_pattern(s.mem, of, repeats.map(Value::boolean), same);
    let r = platform::make(s.interpreter, s.mem, Home::CanvasPattern, state);
    Ok(Value::object(r))
}

fn made_pattern(mem: &mut Mem, of: Value, repeats: [Value; 2], matrix: [Value; 6]) -> Value {
    let mut print = Print::default();
    print.word(print_at(mem, of));
    let cells = [Value::int(gradient::PATTERN), of];
    let cells = cells.into_iter().chain(repeats).chain(matrix);
    printed(mem, print, cells.collect())
}

fn turn_pattern(s: &mut Step<'_, '_>) -> Result<Value, Next> {
    let matrix = plane(s, 0)?;
    let this = s.object(B);
    let of = Row::at(platform::state(s.mem, this));
    let get = |at: u32| {
        let v = s.mem.get(of).cells.get(s.mem, at);
        v.expect("a pattern has them")
    };
    let picture = get(pattern::PICTURE);
    let repeats = [get(pattern::REPEATS), get(pattern::REPEATS + 1)];
    let state = made_pattern(s.mem, picture, repeats, matrix.map(Value::number));
    platform::set(s.mem, this, Home::CanvasPattern, state);
    Ok(Value::UNDEFINED)
}

/// What a context draws with now: a colour as a number, or the `Row` of a gradient or a pattern, and its print.
pub fn ink(mem: &Mem, state: Ref<Row>, at: u32) -> (Value, u64) {
    match state::get(mem, state, at).as_object() {
        Some(object) => {
            let object: Ref<Object> = object;
            let of = platform::state(mem, object);
            (of, print_at(mem, of))
        }
        None => {
            let color = state::get(mem, state, at + 1);
            (color, number_of(color) as u64)
        }
    }
}

pub const MEMBERS: &[Built] = &[
    super::steps("createLinearGradient", |s| early(linear(s))),
    super::steps("createRadialGradient", |s| early(radial(s))),
    super::steps("createConicGradient", |s| early(conic(s))),
    super::steps("createPattern", |s| early(create_pattern(s))),
];

pub const GRADIENT: &[Built] = &[super::steps("addColorStop", |s| early(add_stop(s)))];

pub const PATTERN: &[Built] = &[super::steps("setTransform", |s| early(turn_pattern(s)))];
