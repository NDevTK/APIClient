//! SVG 2 §4.5 DOM interfaces for basic data types and the attributes of its elements that are objects of these: an object of one is of an
//! attribute, whose text it reads each time and writes, or of a list, or of nobody. What a list has is read of its attribute's text
//! once for each text. Chrome 159's answers are followed where SVG 2 differs: the matrices are SVG 1.1's, and consolidate() leaves
//! the attribute as it is.
//!
//! Residual: what the layout says: `textLength` of an element without the attribute, getBBox(), getCTM(), the geometry of paths and texts,
//! and the animations, whose `animVal` is the base value. The diffs of the layout of SVG build them; until then such a member is absent.

use crate::convert;
use crate::exception;
use crate::given::{Given, GivenText};
use crate::member::{Built, attribute, attribute_of_steps, does, steps};
use crate::platform;
use crate::svg_length;
use crate::tree::or_null;
use renderer_content::store::Name;
use renderer_css::numeric::Unit as Relative;
use renderer_dom::node::Node;
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{C, Early, Next, Step};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;

/// The cells of the state of every object here: the element or the list or the transform it is of, the attribute of the element, and
/// whether a script may not write it.
const OWNER: u32 = 0;
const ATTRIBUTE: u32 = 1;
const FIXED: u32 = 2;
/// Of an `SVGAnimated…`: the name of the member that gave it.
const MEMBER: u32 = 3;
/// Of a list: the text its items were read of, and a `Row` of them.
const SEEN: u32 = 3;
const ITEMS: u32 = 4;
/// Of any other, where it is not of an attribute: its numbers, and the unit of the first.
const NUMBERS: u32 = 3;
const UNIT: u32 = NUMBERS + COUNT as u32;
/// Of a length or an angle of an attribute that a script wrote by it: the text, which has six digits, and the whole number.
const WRITTEN: u32 = 3;
const WHOLE: u32 = 4;

/// Numbers that an object has at most, a transform's: its type and angle, the centre of a rotation, and the matrix.
const COUNT: usize = 10;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct Values {
    numbers: [f64; COUNT],
    unit: Unit,
}

macro_rules! units {
    ($($name:ident $text:literal,)*) => {
        /// The units of a length by their `SVG_LENGTHTYPE_…` from 1 on, then those of an angle.
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
        enum Unit { #[default] $($name,)* }
        impl Unit {
            const ALL: &[Unit] = &[$(Unit::$name,)*];
            fn text(self) -> &'static str {
                match self { $(Unit::$name => $text,)* }
            }
        }
    };
}
units! {
    Number "", Percentage "%", Em "em", Ex "ex", Px "px", Cm "cm", Mm "mm", In "in", Pt "pt", Pc "pc",
    Rem "rem", Ch "ch", Ic "ic", Cap "cap", Lh "lh", Rlh "rlh", Vw "vw", Vh "vh", Vi "vi", Vb "vb", Vmin "vmin", Vmax "vmax",
    Svw "svw", Svh "svh", Lvw "lvw", Lvh "lvh", Dvw "dvw", Dvh "dvh", Cqw "cqw", Cqh "cqh", Cqi "cqi", Cqb "cqb", Q "q",
    Deg "deg", Rad "rad", Grad "grad",
}

impl Unit {
    fn of(text: &str) -> Option<Unit> {
        let is = |unit: &&Unit| unit.text().eq_ignore_ascii_case(text);
        Unit::ALL.iter().find(is).copied()
    }

    fn is_angle(self) -> bool {
        matches!(self, Unit::Deg | Unit::Rad | Unit::Grad)
    }

    /// `unitType` of a length or an angle.
    fn number(self, home: Home) -> i32 {
        if home == Home::SVGAngle {
            return match self {
                Unit::Number => 1,
                Unit::Deg => 2,
                Unit::Rad => 3,
                Unit::Grad => 4,
                _ => 0,
            };
        }
        let place = self as i32 + 1;
        if place <= Unit::Pc as i32 + 1 {
            place
        } else {
            0
        }
    }

    fn numbered(home: Home, number: f64) -> Option<Unit> {
        let all = Unit::ALL.iter();
        let is = |unit: &&Unit| f64::from(unit.number(home)) == number;
        all.filter(|unit| number != 0.0 && unit.is_angle() <= (home == Home::SVGAngle))
            .find(is)
            .copied()
    }

    /// What the styles and the boxes make of it.
    fn relative(self) -> Option<Relative> {
        match self {
            Unit::Percentage => Some(Relative::Percent),
            _ if self.factor().is_some() => None,
            _ => Relative::of(self.text()),
        }
    }

    /// Units of the user that one is, or degrees. None for one that is relative. Chrome 159 has those of angles in 32 bits.
    fn factor(self) -> Option<f64> {
        let factor = match self {
            Unit::Number | Unit::Px | Unit::Deg => 1.0,
            Unit::Cm => 96.0 / 2.54,
            Unit::Mm => 96.0 / 25.4,
            Unit::Q => 96.0 / 101.6,
            Unit::In => 96.0,
            Unit::Pt => 96.0 / 72.0,
            Unit::Pc => 16.0,
            Unit::Rad => f64::from(180.0 / std::f32::consts::PI),
            Unit::Grad => f64::from(0.9_f32),
            _ => return None,
        };
        Some(factor)
    }
}

/// How the text of an attribute is one of the kinds of value, with what it is where it says none.
enum What {
    Text,
    /// The `n`th number of the text, the first where there are fewer.
    Number(usize, f64),
    Integer(usize, i32),
    Boolean,
    /// Words by their numbers from 1 on.
    Word(&'static [&'static str], i32),
    /// One object, by the text that stands for a missing one.
    Object(&'static str),
    List,
}

const UNITS: &[&str] = &["userSpaceOnUse", "objectBoundingBox"];
const CHANNELS: &[&str] = &["R", "G", "B", "A"];
const BLENDS: &[&str] = &[
    "normal",
    "multiply",
    "screen",
    "darken",
    "lighten",
    "overlay",
    "color-dodge",
    "color-burn",
    "hard-light",
    "soft-light",
    "difference",
    "exclusion",
    "hue",
    "saturation",
    "color",
    "luminosity",
];

/// Whether an attribute of an interface is an object of this file, which is one of the interface `of`.
pub fn is_built(home: Home, member: &str, of: Home) -> bool {
    home.is(Home::SVGElement) && member != "textLength" && what(home, member, of).is_some()
}

/// The content attribute of a member and what its text is. The defaults are what Chrome 159 says of an element without attributes.
fn what(home: Home, member: &str, of: Home) -> Option<(&'static str, What)> {
    use Home as H;
    let filter = home.interface().members.iter().any(|m| m.name == "result");
    Some(match of {
        H::SVGAnimatedString => (
            match member {
                "className" => "class",
                "in1" => "in",
                "in2" => "in2",
                "result" => "result",
                "target" => "target",
                "href" => "href",
                _ => return None,
            },
            What::Text,
        ),
        H::SVGAnimatedLength => {
            let content = [
                "x",
                "y",
                "width",
                "height",
                "cx",
                "cy",
                "r",
                "rx",
                "ry",
                "fx",
                "fy",
                "fr",
                "x1",
                "y1",
                "x2",
                "y2",
                "refX",
                "refY",
                "markerWidth",
                "markerHeight",
                "startOffset",
            ];
            let content = content.into_iter().find(|name| *name == member)?;
            let is_size = matches!(member, "width" | "height");
            let missing = match home {
                H::SVGSVGElement if is_size => "100%",
                H::SVGMaskElement | H::SVGFilterElement if is_size => "120%",
                H::SVGMaskElement | H::SVGFilterElement => "-10%",
                H::SVGLinearGradientElement if member == "x2" => "100%",
                H::SVGLinearGradientElement => "0%",
                H::SVGRadialGradientElement if member == "fr" => "0%",
                H::SVGRadialGradientElement => "50%",
                H::SVGMarkerElement if member.starts_with("marker") => "3",
                _ if filter && is_size => "100%",
                _ if filter => "0%",
                _ => "0",
            };
            (content, What::Object(missing))
        }
        H::SVGAnimatedNumber => {
            let shadow = f64::from(u8::from(home == H::SVGFEDropShadowElement)) * 2.0;
            let (content, place, missing) = match member {
                "stdDeviationX" => ("stdDeviation", 0, shadow),
                "stdDeviationY" => ("stdDeviation", 1, shadow),
                "radiusX" => ("radius", 0, 0.0),
                "radiusY" => ("radius", 1, 0.0),
                "baseFrequencyX" => ("baseFrequency", 0, 0.0),
                "baseFrequencyY" => ("baseFrequency", 1, 0.0),
                "kernelUnitLengthX" => ("kernelUnitLength", 0, 0.0),
                "kernelUnitLengthY" => ("kernelUnitLength", 1, 0.0),
                "dx" => ("dx", 0, shadow),
                "dy" => ("dy", 0, shadow),
                "divisor" => ("divisor", 0, 1.0),
                "slope" => ("slope", 0, 1.0),
                "amplitude" => ("amplitude", 0, 1.0),
                "exponent" => ("exponent", 0, 1.0),
                "specularExponent" => ("specularExponent", 0, 1.0),
                "surfaceScale" => ("surfaceScale", 0, 1.0),
                "diffuseConstant" => ("diffuseConstant", 0, 1.0),
                "specularConstant" => ("specularConstant", 0, 1.0),
                _ => {
                    let others = [
                        "pathLength",
                        "offset",
                        "k1",
                        "k2",
                        "k3",
                        "k4",
                        "bias",
                        "scale",
                        "seed",
                        "intercept",
                        "x",
                        "y",
                        "z",
                        "azimuth",
                        "elevation",
                        "pointsAtX",
                        "pointsAtY",
                        "pointsAtZ",
                        "limitingConeAngle",
                    ];
                    (others.into_iter().find(|name| *name == member)?, 0, 0.0)
                }
            };
            (content, What::Number(place, missing))
        }
        H::SVGAnimatedInteger => match member {
            "orderX" => ("order", What::Integer(0, 3)),
            "orderY" => ("order", What::Integer(1, 3)),
            "targetX" => ("targetX", What::Integer(0, 0)),
            "targetY" => ("targetY", What::Integer(0, 0)),
            "numOctaves" => ("numOctaves", What::Integer(0, 1)),
            _ => return None,
        },
        H::SVGAnimatedBoolean if member == "preserveAlpha" => ("preserveAlpha", What::Boolean),
        H::SVGAnimatedEnumeration => {
            let word = What::Word;
            match (home, member) {
                (_, "lengthAdjust") => ("lengthAdjust", word(&["spacing", "spacingAndGlyphs"], 1)),
                (_, "method") => ("method", word(&["align", "stretch"], 1)),
                (_, "side") => ("side", word(&["left", "right"], 1)),
                (_, "spacing") => ("spacing", word(&["auto", "exact"], 2)),
                (_, "markerUnits") => ("markerUnits", word(&["userSpaceOnUse", "strokeWidth"], 2)),
                (_, "orientType") => ("orient", word(&["auto", "0"], 2)),
                (_, "gradientUnits") => ("gradientUnits", word(UNITS, 2)),
                (_, "patternUnits") => ("patternUnits", word(UNITS, 2)),
                (_, "patternContentUnits") => ("patternContentUnits", word(UNITS, 1)),
                (_, "clipPathUnits") => ("clipPathUnits", word(UNITS, 1)),
                (_, "maskUnits") => ("maskUnits", word(UNITS, 2)),
                (_, "maskContentUnits") => ("maskContentUnits", word(UNITS, 1)),
                (_, "filterUnits") => ("filterUnits", word(UNITS, 2)),
                (_, "primitiveUnits") => ("primitiveUnits", word(UNITS, 1)),
                (_, "spreadMethod") => ("spreadMethod", word(&["pad", "reflect", "repeat"], 1)),
                (_, "mode") => ("mode", word(BLENDS, 1)),
                (_, "edgeMode") => ("edgeMode", word(&["duplicate", "wrap", "none"], 1)),
                (_, "xChannelSelector") => ("xChannelSelector", word(CHANNELS, 4)),
                (_, "yChannelSelector") => ("yChannelSelector", word(CHANNELS, 4)),
                (_, "stitchTiles") => ("stitchTiles", word(&["stitch", "noStitch"], 2)),
                (H::SVGFECompositeElement, _) => (
                    "operator",
                    word(
                        &["over", "in", "out", "atop", "xor", "arithmetic", "lighter"],
                        1,
                    ),
                ),
                (H::SVGFEMorphologyElement, _) => ("operator", word(&["erode", "dilate"], 1)),
                (H::SVGFETurbulenceElement, _) => {
                    ("type", word(&["fractalNoise", "turbulence"], 2))
                }
                (H::SVGFEColorMatrixElement, _) => (
                    "type",
                    word(&["matrix", "saturate", "hueRotate", "luminanceToAlpha"], 1),
                ),
                (_, "type") => (
                    "type",
                    word(&["identity", "table", "discrete", "linear", "gamma"], 1),
                ),
                _ => return None,
            }
        }
        H::SVGAnimatedRect if member == "viewBox" => ("viewBox", What::Object("0 0 0 0")),
        H::SVGAnimatedPreserveAspectRatio => ("preserveAspectRatio", What::Object("xMidYMid meet")),
        H::SVGAnimatedAngle => ("orient", What::Object("0")),
        H::SVGAnimatedTransformList | H::SVGAnimatedLengthList | H::SVGAnimatedNumberList => {
            let content = [
                "transform",
                "gradientTransform",
                "patternTransform",
                "x",
                "y",
                "dx",
                "dy",
                "rotate",
                "values",
                "tableValues",
                "kernelMatrix",
            ];
            (
                content.into_iter().find(|name| *name == member)?,
                What::List,
            )
        }
        H::SVGStringList => match member {
            "requiredExtensions" => ("requiredExtensions", What::List),
            "systemLanguage" => ("systemLanguage", What::List),
            _ => return None,
        },
        H::SVGPointList => ("points", What::List),
        _ => return None,
    })
}

/// The interface of what an animated attribute's `baseVal` is.
fn base(of: Home) -> Home {
    match of {
        Home::SVGAnimatedLength => Home::SVGLength,
        Home::SVGAnimatedRect => Home::SVGRect,
        Home::SVGAnimatedPreserveAspectRatio => Home::SVGPreserveAspectRatio,
        Home::SVGAnimatedAngle => Home::SVGAngle,
        Home::SVGAnimatedTransformList => Home::SVGTransformList,
        Home::SVGAnimatedLengthList => Home::SVGLengthList,
        Home::SVGAnimatedNumberList => Home::SVGNumberList,
        _ => unreachable!("{of:?} has no object as its value"),
    }
}

/// The interface of the items of a list, a text's where they are none.
fn item(of: Home) -> Option<Home> {
    match of {
        Home::SVGLengthList => Some(Home::SVGLength),
        Home::SVGNumberList => Some(Home::SVGNumber),
        Home::SVGPointList => Some(Home::SVGPoint),
        Home::SVGTransformList => Some(Home::SVGTransform),
        _ => None,
    }
}

pub fn is_list(home: Home) -> bool {
    home == Home::SVGStringList || item(home).is_some()
}

fn state(mem: &Mem, r: Ref<Object>) -> Cells {
    *mem.get(Row::at(platform::state(mem, r))).cells
}

fn cell(mem: &Mem, r: Ref<Object>, i: u32) -> Value {
    state(mem, r).get(mem, i).unwrap_or(Value::HOLE)
}

fn set_cell(mem: &mut Mem, r: Ref<Object>, i: u32, v: Value) {
    let cells = state(mem, r);
    cells.set(mem, i, v);
}

fn home_of(mem: &Mem, r: Ref<Object>) -> Home {
    platform::home(mem, r).expect("an object of this file")
}

/// Makes an object, of an owner by one of its attributes or of none.
fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    home: Home,
    owner: Value,
    [name, fixed]: [Value; 2],
    more: &[Value],
) -> Ref<Object> {
    let cells = [owner, name, fixed].into_iter().chain(more.iter().copied());
    let cells = List::default().extend(mem, cells);
    let state = Row::value(Row::of(mem, cells));
    platform::make(interpreter, mem, home, state)
}

/// An object of nobody, with these values.
fn free(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    home: Home,
    owner: Value,
    values: &Values,
) -> Ref<Object> {
    let numbers = values.numbers.iter().map(|n| Value::number(*n));
    let unit = std::iter::once(Value::int(values.unit as i32));
    let more: Vec<Value> = numbers.chain(unit).collect();
    make(
        interpreter,
        mem,
        home,
        owner,
        [Value::HOLE, Value::FALSE],
        &more,
    )
}

/// [SameObject] of an object under a member's name.
fn same(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    name: &str,
    home: Home,
    given: [Value; 3],
    more: &[Value],
) -> Value {
    let made = platform::same_of(interpreter, mem, r, name, home);
    let of = made.as_object().expect("an object");
    if platform::state(mem, of) == Value::HOLE {
        let cells = List::default().extend(mem, given.into_iter().chain(more.iter().copied()));
        let state = Row::value(Row::of(mem, cells));
        platform::set(mem, of, home, state);
    }
    made
}

/// The attribute of an element's interface that is an object: `Does::Object` of the member's.
pub fn get(call: &mut Call<'_, '_>, member: &str, of: Home) -> Result<Value, Stop> {
    let (this, store) = (call.this_node(), call.interpreter.store);
    let home = platform::interface_of(store, call.mem, this).expect("an element");
    let (content, _) = what(home, member, of).expect("built, so it is known");
    let given = [
        Value::object(this),
        Value::name(store.name(content).0),
        Value::boolean(member == "animatedPoints"),
    ];
    let more = if is_list(of) {
        [Value::HOLE; 2]
    } else {
        [Value::name(store.name(member).0), Value::HOLE]
    };
    let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
    Ok(same(interpreter, mem, this, member, of, given, &more))
}

/// The text of an element's attribute; `href` may be XLink's.
fn text_of(store: &Store, mem: &Mem, element: Ref<Node>, name: Name) -> Option<Value> {
    attributes::get(mem, element, QName::plain(name)).or_else(|| {
        let is_link = name == store.name("href");
        let old = is_link.then(|| attributes::linked(store, mem, element));
        Some(old.flatten()?.1)
    })
}

/// The same as an animation has it be, of an object that says so.
fn text_in(
    store: &Store,
    mem: &Mem,
    element: Ref<Node>,
    name: Name,
    is_animated: bool,
) -> Option<Value> {
    let animated = is_animated.then(|| attributes::animated(store, mem, element, name));
    animated
        .flatten()
        .or_else(|| text_of(store, mem, element, name))
}

fn string(store: &Store, mem: &Mem, v: Value) -> String {
    text::whole(store, mem, v).to_string()
}

fn write(call: &mut Call<'_, '_>, element: Ref<Node>, name: Name, value: &str) {
    write_of(call.interpreter, call.mem, element, name, value);
}

fn write_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
    name: Name,
    value: &str,
) {
    let value = Value::name(interpreter.store.name(value).0);
    crate::element::change_of(interpreter, mem, element, QName::plain(name), Some(value));
}

/// SVG 2 §8.6: the size that the `viewBox` of an element gives to what is in it, or none where it gives none.
pub fn view_box(store: &Store, mem: &Mem, element: Ref<Node>) -> Option<[f64; 2]> {
    let text = text_of(store, mem, element, store.name("viewBox"))?;
    let text = string(store, mem, text);
    let [_, _, width, height, ..] = read_whole(Home::SVGRect, text.trim_matches(is_space))?.numbers;
    (width > 0.0 && height > 0.0).then_some([width, height])
}

/// Of an `SVGAnimated…`: its element, the attribute and what that is.
fn animated(call: &Call<'_, '_>) -> (Ref<Node>, Name, What) {
    animated_of(call.interpreter.store, call.mem, call.this_node())
}

/// The element that an animated object stands for an attribute of, and that attribute.
pub fn attribute_of(store: &Store, mem: &Mem, animated: Ref<Object>) -> (Ref<Node>, Name) {
    let (element, name, _) = animated_of(store, mem, animated);
    (element, name)
}

fn animated_of(store: &Store, mem: &Mem, this: Ref<Object>) -> (Ref<Node>, Name, What) {
    let element = cell(mem, this, OWNER).as_object().expect("its element");
    let member = Name(cell(mem, this, MEMBER).as_name().expect("its member"));
    let home = platform::interface_of(store, mem, element).expect("an element");
    let member = store.text(member).to_string();
    let (content, what) = what(home, &member, home_of(mem, this)).expect("what it was made for");
    (element, store.name(content), what)
}

fn value(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let (element, content, what) = animated(call);
    let store = call.interpreter.store;
    let given = text_in(store, call.mem, element, content, name == "animVal");
    if let What::Object(_) | What::List = what {
        let this = call.this_node();
        let of = base(home_of(call.mem, this));
        let state = [
            Value::object(element),
            Value::name(content.0),
            Value::boolean(name == "animVal"),
        ];
        let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
        return Ok(same(
            interpreter,
            mem,
            this,
            name,
            of,
            state,
            &[Value::HOLE; 2],
        ));
    }
    let written = given.map(|given| string(store, call.mem, given));
    Ok(match what {
        What::Text => given.unwrap_or(Value::name(Name::EMPTY.0)),
        What::Number(place, missing) => {
            let found = written.as_deref().and_then(|text| nth(text, place));
            Value::number(found.unwrap_or(missing))
        }
        What::Integer(place, missing) => {
            let found = written.as_deref().and_then(|text| nth(text, place));
            let found = found.filter(|found| found.fract() == 0.0);
            Value::int(found.map_or(missing, |found| found as i32))
        }
        What::Boolean => Value::boolean(written.as_deref() == Some("true")),
        What::Word(_, _) if content == store.name("orient") => {
            Value::int(match written.as_deref() {
                Some("auto") => 1,
                Some("auto-start-reverse") => 0,
                _ => 2,
            })
        }
        What::Word(words, missing) => {
            let found = words
                .iter()
                .position(|word| Some(*word) == written.as_deref());
            Value::int(found.map_or(missing, |found| found as i32 + 1))
        }
        What::Object(_) | What::List => unreachable!("given before"),
    })
}

/// The number at a place of a text of one or two, a percentage as a part of 1.
fn nth(text: &str, place: usize) -> Option<f64> {
    let mut numbers = Vec::new();
    let mut at = Reader(text.trim_matches(is_space));
    while !at.0.is_empty() {
        let number = at.number()?;
        let is_part = at.0.starts_with('%');
        at.0 = &at.0[usize::from(is_part)..];
        numbers.push(if is_part { number / 100.0 } else { number });
        at.separator();
    }
    if numbers.len() > 2 {
        return None;
    }
    let found = numbers.get(place).or(numbers.first())?;
    Some(f64::from(*found as f32))
}

fn set_value(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (element, content, what) = animated(call);
    let (store, given) = (call.interpreter.store, call.given(0));
    let number = given.as_number().unwrap_or(0.0);
    let pair = |call: &Call<'_, '_>, place: usize, missing: f64| {
        let written = text_of(store, call.mem, element, content);
        let written = written.map(|given| string(store, call.mem, given));
        let old = |i| written.as_deref().and_then(|text| nth(text, i));
        let mut both = [0, 1].map(|i| old(i).unwrap_or(missing));
        both[place] = number;
        format!("{} {}", shown(both[0]), shown(both[1]))
    };
    let is_pair = [
        "stdDeviation",
        "radius",
        "baseFrequency",
        "kernelUnitLength",
        "order",
    ];
    let is_pair = is_pair.iter().any(|name| store.name(name) == content);
    let written = match what {
        What::Text => {
            // One that has XLink's alone keeps it. In Chrome 159 only `baseVal` says the new text then, which markup does not show.
            let plain = QName::plain(content);
            let old = attributes::linked(store, call.mem, element);
            let old = old.filter(|_| content == store.name("href"));
            let name = match attributes::get(call.mem, element, plain) {
                Some(_) => plain,
                None => old.map_or(plain, |old| old.0),
            };
            crate::element::change(call, element, name, Some(given));
            return Ok(Value::UNDEFINED);
        }
        What::Number(place, missing) if is_pair => pair(call, place, missing),
        What::Integer(place, missing) if is_pair => pair(call, place, f64::from(missing)),
        What::Number(..) | What::Integer(..) => shown(number),
        What::Boolean => (given == Value::TRUE).to_string(),
        What::Word(words, _) => {
            if number == 0.0 {
                let why = "The enumeration value provided is 0, which is not settable.";
                return Err(crate::member::type_error(call, why));
            }
            let Some(word) = words.get(number as usize - 1) else {
                let why = format!(
                    "The enumeration value provided ({number}) is larger than the largest allowed value ({}).",
                    words.len()
                );
                return Err(crate::member::type_error(call, &why));
            };
            (*word).to_owned()
        }
        What::Object(_) | What::List => unreachable!("an object is not set"),
    };
    write(call, element, content, &written);
    Ok(Value::UNDEFINED)
}

/// `baseVal` that a script sets and `animVal`, and the two where they are objects.
pub const ANIMATED: &[Built] = &[
    attribute("baseVal", |call| value(call, "baseVal"), set_value),
    does("animVal", |call| value(call, "animVal")),
];
pub const ANIMATED_OBJECT: &[Built] = &[
    does("baseVal", |call| value(call, "baseVal")),
    does("animVal", |call| value(call, "animVal")),
];

// The texts.

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}')
}

/// A number as `%g` writes it, as Chrome does an SVG attribute's.
fn shown(n: f64) -> String {
    let mut text = String::new();
    renderer_css::numeric::write(n, &mut text);
    text
}

/// What is left of a text that is read.
struct Reader<'a>(&'a str);

impl Reader<'_> {
    /// SVG 2 §4.2 `<number>`, as a float.
    fn number(&mut self) -> Option<f64> {
        let bytes = self.0.as_bytes();
        let digits = |mut at: usize| {
            while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
            at
        };
        let begin = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
        let mut end = digits(begin);
        let mut has_digits = end > begin;
        if bytes.get(end) == Some(&b'.') && digits(end + 1) > end + 1 {
            end = digits(end + 1);
            has_digits = true;
        }
        if !has_digits {
            return None;
        }
        if matches!(bytes.get(end), Some(b'e' | b'E')) {
            let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
            let last = digits(end + 1 + sign);
            if last > end + 1 + sign {
                end = last;
            }
        }
        let number: f64 = self.0[..end].parse().ok()?;
        self.0 = &self.0[end..];
        let number = f64::from(number as f32);
        number.is_finite().then_some(number)
    }

    fn spaces(&mut self) {
        self.0 = self.0.trim_start_matches(is_space);
    }

    /// Space with at most one comma in it: whether there was a comma.
    fn separator(&mut self) -> bool {
        self.spaces();
        let has_comma = self.0.starts_with(',');
        self.0 = &self.0[usize::from(has_comma)..];
        self.spaces();
        has_comma
    }

    /// Letters and percent signs.
    fn word(&mut self) -> &str {
        let is = |c: char| !(c.is_ascii_alphabetic() || c == '%');
        let end = self.0.find(is).unwrap_or(self.0.len());
        let (word, rest) = self.0.split_at(end);
        self.0 = rest;
        word
    }
}

const ALIGNS: [&str; 10] = [
    "none", "xMinYMin", "xMidYMin", "xMaxYMin", "xMinYMid", "xMidYMid", "xMaxYMid", "xMinYMax",
    "xMidYMax", "xMaxYMax",
];

fn of_numbers(given: &[f64]) -> Values {
    let mut values = Values::default();
    values.numbers[..given.len()].copy_from_slice(given);
    values
}

/// Reads one object of the interface.
fn read(home: Home, given: &mut Reader<'_>) -> Option<Values> {
    match home {
        Home::SVGLength | Home::SVGAngle => {
            let number = given.number()?;
            let unit = Unit::of(given.word())?;
            let is_one = match home {
                Home::SVGAngle => unit == Unit::Number || unit.is_angle(),
                _ => !unit.is_angle(),
            };
            let mut values = of_numbers(&[number]);
            values.unit = unit;
            is_one.then_some(values)
        }
        Home::SVGNumber => Some(of_numbers(&[given.number()?])),
        Home::SVGPoint => {
            let x = given.number()?;
            given.separator();
            Some(of_numbers(&[x, given.number()?]))
        }
        Home::SVGRect => {
            let mut all = [0.0; 4];
            for (i, number) in all.iter_mut().enumerate() {
                if i > 0 {
                    given.separator();
                }
                *number = given.number()?;
            }
            Some(of_numbers(&all))
        }
        Home::SVGPreserveAspectRatio => {
            let word = given.word().to_owned();
            let align = ALIGNS.iter().position(|align| *align == word)?;
            given.spaces();
            let fits = match given.word() {
                "" | "meet" => 1.0,
                "slice" => 2.0,
                _ => return None,
            };
            Some(of_numbers(&[align as f64 + 1.0, fits]))
        }
        Home::SVGTransform => {
            let word = given.word().to_owned();
            given.spaces();
            given.0 = given.0.strip_prefix('(')?;
            given.spaces();
            let mut all = Vec::new();
            while !given.0.starts_with(')') {
                all.push(given.number()?);
                let has_comma = given.separator();
                if has_comma && given.0.starts_with(')') {
                    return None;
                }
            }
            given.0 = &given.0[1..];
            Some(match (word.as_str(), &all[..]) {
                ("matrix", [a, b, c, d, e, f]) => {
                    transform(1, 0.0, [0.0; 2], [*a, *b, *c, *d, *e, *f])
                }
                ("translate", [x]) => translated(*x, 0.0),
                ("translate", [x, y]) => translated(*x, *y),
                ("scale", [x]) => scaled(*x, *x),
                ("scale", [x, y]) => scaled(*x, *y),
                ("rotate", [angle]) => rotated(*angle, 0.0, 0.0),
                ("rotate", [angle, x, y]) => rotated(*angle, *x, *y),
                ("skewX", [angle]) => skewed(*angle, true),
                ("skewY", [angle]) => skewed(*angle, false),
                _ => return None,
            })
        }
        _ => unreachable!("{home:?} has no text"),
    }
}

/// One object that is all of a text.
fn read_whole(home: Home, given: &str) -> Option<Values> {
    let mut given = Reader(given);
    let values = read(home, &mut given)?;
    given.0.is_empty().then_some(values)
}

fn written(home: Home, of: &Values) -> String {
    let n = &of.numbers;
    let all = |numbers: &[f64]| {
        let numbers: Vec<String> = numbers.iter().map(|n| shown(*n)).collect();
        numbers.join(" ")
    };
    match home {
        Home::SVGLength | Home::SVGAngle => shown(n[0]) + of.unit.text(),
        Home::SVGNumber => shown(n[0]),
        Home::SVGPoint => all(&n[..2]),
        Home::SVGRect => all(&n[..4]),
        Home::SVGPreserveAspectRatio => {
            let fits = if n[1] == 2.0 { "slice" } else { "meet" };
            format!("{} {fits}", ALIGNS[n[0] as usize - 1])
        }
        Home::SVGTransform => {
            let [_, angle, x, y, matrix @ ..] = n;
            match n[0] as i32 {
                2 => format!("translate({})", all(&matrix[4..])),
                3 => format!("scale({})", all(&[matrix[0], matrix[3]])),
                4 if (*x, *y) == (0.0, 0.0) => format!("rotate({})", shown(*angle)),
                4 => format!("rotate({})", all(&[*angle, *x, *y])),
                5 => format!("skewX({})", shown(*angle)),
                6 => format!("skewY({})", shown(*angle)),
                _ => format!("matrix({})", all(matrix)),
            }
        }
        _ => unreachable!("{home:?} has no text"),
    }
}

// The matrices of css-transforms-1 §12: [a, b, c, d, e, f].

type Matrix = [f64; 6];
const SAME: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn times(m: Matrix, n: Matrix) -> Matrix {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}

fn turn(degrees: f64) -> Matrix {
    let (sin, cos) = (
        math::sin(degrees.to_radians()),
        math::cos(degrees.to_radians()),
    );
    [cos, sin, -sin, cos, 0.0, 0.0]
}

fn slant(degrees: f64, is_x: bool) -> Matrix {
    let by = math::tan(degrees.to_radians());
    if is_x {
        [1.0, 0.0, by, 1.0, 0.0, 0.0]
    } else {
        [1.0, by, 0.0, 1.0, 0.0, 0.0]
    }
}

fn moved(x: f64, y: f64) -> Matrix {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

fn transform(kind: i32, angle: f64, [x, y]: [f64; 2], matrix: Matrix) -> Values {
    let mut all = vec![f64::from(kind), angle, x, y];
    all.extend(matrix);
    of_numbers(&all)
}

fn translated(x: f64, y: f64) -> Values {
    transform(2, 0.0, [0.0; 2], moved(x, y))
}

fn scaled(x: f64, y: f64) -> Values {
    transform(3, 0.0, [0.0; 2], [x, 0.0, 0.0, y, 0.0, 0.0])
}

fn rotated(angle: f64, x: f64, y: f64) -> Values {
    let matrix = times(times(moved(x, y), turn(angle)), moved(-x, -y));
    transform(4, angle, [x, y], matrix)
}

fn skewed(angle: f64, is_x: bool) -> Values {
    transform(
        if is_x { 5 } else { 6 },
        angle,
        [0.0; 2],
        slant(angle, is_x),
    )
}

fn matrix_of(values: &Values) -> Matrix {
    values.numbers[4..].try_into().expect("six numbers")
}

// The objects.

/// What an object has now.
fn load(call: &Call<'_, '_>, r: Ref<Object>) -> Values {
    load_of(call.interpreter.store, call.mem, r)
}

fn load_of(store: &Store, mem: &Mem, r: Ref<Object>) -> Values {
    match transform_of(mem, r) {
        Some(of) => of_numbers(&matrix_of(&load_own(store, mem, of))),
        None => load_own(store, mem, r),
    }
}

/// The transform whose matrix this is.
fn transform_of(mem: &Mem, r: Ref<Object>) -> Option<Ref<Object>> {
    let owner = cell(mem, r, OWNER).as_object();
    owner.filter(|_| home_of(mem, r) == Home::SVGMatrix)
}

fn load_own(store: &Store, mem: &Mem, r: Ref<Object>) -> Values {
    let home = home_of(mem, r);
    let owner = cell(mem, r, OWNER).as_object();
    if let Some(element) = owner.filter(|r| mem.get(*r).is_node()) {
        let name = Name(cell(mem, r, ATTRIBUTE).as_name().expect("its attribute"));
        let is_animated = cell(mem, r, FIXED) == Value::TRUE;
        let given = text_in(store, mem, element, name, is_animated);
        let given = given.map(|given| string(store, mem, given));
        let read = |text: &str| read_whole(home, text.trim_matches(is_space));
        let mut found = given.as_deref().and_then(read);
        if let (Some(values), Some(text)) = (&mut found, cell(mem, r, WRITTEN).as_name())
            && given.as_deref() == Some(&*store.text(Name(text)).to_string())
            && let Some(whole) = cell(mem, r, WHOLE).as_number()
        {
            values.numbers[0] = whole;
        }
        return found.unwrap_or_else(|| {
            // What stands for a missing one stands for a wrong one only where the attribute has a size of its own.
            let of = platform::interface_of(store, mem, element).expect("an element");
            let content = store.text(name).to_string();
            let what = Home::all().find_map(|animated| match what(of, &content, animated) {
                Some((_, What::Object(missing))) if base(animated) == home => Some(missing),
                _ => None,
            });
            let missing = what.unwrap_or("0");
            let missing = if given.is_some() && home == Home::SVGLength {
                "0"
            } else {
                missing
            };
            read_whole(home, missing).expect("a default is one")
        });
    }
    let cells = state(mem, r);
    let mut values = Values::default();
    for (i, number) in values.numbers.iter_mut().enumerate() {
        let v = cells.get(mem, NUMBERS + i as u32);
        *number = v.and_then(Value::as_number).unwrap_or(0.0);
    }
    let unit = cells.get(mem, UNIT).and_then(Value::as_int);
    values.unit = Unit::ALL[unit.unwrap_or(0) as usize];
    values
}

/// Gives it new values, and with it the attribute that it is of.
fn save(call: &mut Call<'_, '_>, r: Ref<Object>, values: &Values) {
    save_of(call.interpreter, call.mem, r, values);
}

fn save_of(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, values: &Values) {
    let (r, values) = match transform_of(mem, r) {
        Some(of) => {
            let matrix = values.numbers[..6].try_into().expect("six numbers");
            (of, &transform(1, 0.0, [0.0; 2], matrix))
        }
        None => (r, values),
    };
    let home = home_of(mem, r);
    let owner = cell(mem, r, OWNER).as_object();
    if let Some(element) = owner.filter(|r| mem.get(*r).is_node()) {
        let name = Name(cell(mem, r, ATTRIBUTE).as_name().expect("its attribute"));
        let text = written(home, values);
        if matches!(home, Home::SVGLength | Home::SVGAngle) {
            let kept = [
                Value::name(interpreter.store.name(&text).0),
                Value::number(values.numbers[0]),
            ];
            let row = Row::at(platform::state(mem, r));
            let cells = std::mem::take(&mut mem.edit(row).cells);
            mem.edit(row).cells = cells.cut(mem, WRITTEN).extend(mem, kept);
        }
        return write_of(interpreter, mem, element, name, &text);
    }
    for (i, number) in values.numbers.iter().enumerate() {
        set_cell(mem, r, NUMBERS + i as u32, Value::number(*number));
    }
    set_cell(mem, r, UNIT, Value::int(values.unit as i32));
    if let Some(list) = owner {
        write_list_of(interpreter, mem, list);
    }
}

const IS_FIXED: [&str; 2] = ["NoModificationAllowedError", "This object is read-only."];

fn is_fixed(call: &mut Call<'_, '_>) -> Result<(), Stop> {
    if cell(call.mem, call.this_node(), FIXED) == Value::TRUE {
        let [name, why] = IS_FIXED;
        return Err(exception::throw(call, name, why));
    }
    Ok(())
}

/// Changes `this`, unless it is read-only.
fn edit(call: &mut Call<'_, '_>, change: impl FnOnce(&mut Values)) -> Result<Value, Stop> {
    is_fixed(call)?;
    let this = call.this_node();
    let mut values = load(call, this);
    change(&mut values);
    save(call, this, &values);
    Ok(Value::UNDEFINED)
}

/// The attribute that is the number at a place.
macro_rules! numbers {
    ($($name:literal $place:literal,)*) => {
        &[$(attribute(
            $name,
            |call| {
                let this = call.this_node();
                Ok(Value::number(load(call, this).numbers[$place]))
            },
            |call| {
                let given = number(call, 0);
                edit(call, |values| values.numbers[$place] = given)
            },
        ),)*]
    };
}

fn number(call: &Call<'_, '_>, i: usize) -> f64 {
    call.given(i).as_number().expect("a number")
}

pub const NUMBER: &[Built] = numbers!["value" 0,];
pub const RECT: &[Built] = numbers!["x" 0, "y" 1, "width" 2, "height" 3,];
pub const POINT: &[Built] = numbers!["x" 0, "y" 1,];
pub const MATRIX: &[Built] = numbers!["a" 0, "b" 1, "c" 2, "d" 3, "e" 4, "f" 5,];

pub const POINT_MOVES: &[Built] = &[does("matrixTransform", |call| {
    let (this, by) = (call.this_node(), call.given_node(0));
    let ([x, y, ..], n) = (load(call, this).numbers, load(call, by).numbers);
    let to = [n[0] * x + n[2] * y + n[4], n[1] * x + n[3] * y + n[5]];
    Ok(new(
        call,
        Home::SVGPoint,
        &of_numbers(&to.map(|n| f64::from(n as f32))),
    ))
})];

/// An object of nobody, with these numbers.
pub fn fresh(s: &mut Step<'_, '_>, home: Home, numbers: &[f64]) -> Value {
    let values = of_numbers(numbers);
    Value::object(free(s.interpreter, s.mem, home, Value::HOLE, &values))
}

fn new(call: &mut Call<'_, '_>, home: Home, values: &Values) -> Value {
    Value::object(free(call.interpreter, call.mem, home, Value::HOLE, values))
}

/// A matrix by another behind it.
fn multiplied(
    call: &mut Call<'_, '_>,
    by: impl FnOnce(&mut Call<'_, '_>) -> Result<Matrix, Stop>,
) -> Result<Value, Stop> {
    let by = by(call)?;
    let this = call.this_node();
    let own = load(call, this).numbers[..6]
        .try_into()
        .expect("six numbers");
    Ok(new(call, Home::SVGMatrix, &of_numbers(&times(own, by))))
}

pub const MATRIX_MAKES: &[Built] = &[
    does("multiply", |call| {
        multiplied(call, |call| {
            let by = call.given_node(0);
            Ok(load(call, by).numbers[..6].try_into().expect("six numbers"))
        })
    }),
    does("translate", |call| {
        multiplied(call, |call| Ok(moved(number(call, 0), number(call, 1))))
    }),
    does("scale", |call| {
        multiplied(call, |call| {
            Ok(matrix_of(&scaled(number(call, 0), number(call, 0))))
        })
    }),
    does("scaleNonUniform", |call| {
        multiplied(call, |call| {
            Ok(matrix_of(&scaled(number(call, 0), number(call, 1))))
        })
    }),
    does("rotate", |call| {
        multiplied(call, |call| Ok(turn(number(call, 0))))
    }),
    does("rotateFromVector", |call| {
        multiplied(call, |call| {
            let (x, y) = (number(call, 0), number(call, 1));
            if x == 0.0 || y == 0.0 {
                let why = "Arguments cannot be zero.";
                return Err(exception::throw(call, "InvalidAccessError", why));
            }
            Ok(turn(math::atan2(y, x).to_degrees()))
        })
    }),
    does("flipX", |call| {
        multiplied(call, |_| Ok(matrix_of(&scaled(-1.0, 1.0))))
    }),
    does("flipY", |call| {
        multiplied(call, |_| Ok(matrix_of(&scaled(1.0, -1.0))))
    }),
    does("skewX", |call| {
        multiplied(call, |call| Ok(slant(number(call, 0), true)))
    }),
    does("skewY", |call| {
        multiplied(call, |call| Ok(slant(number(call, 0), false)))
    }),
    does("inverse", |call| {
        let this = call.this_node();
        let [a, b, c, d, e, f, ..] = load(call, this).numbers;
        let by = a * d - b * c;
        if by == 0.0 || !by.is_finite() {
            let why = "The matrix is not invertible.";
            return Err(exception::throw(call, "InvalidStateError", why));
        }
        let made = [
            d / by,
            -b / by,
            -c / by,
            a / by,
            (c * f - d * e) / by,
            (b * e - a * f) / by,
        ];
        Ok(new(call, Home::SVGMatrix, &of_numbers(&made)))
    }),
];

/// User units that one of the unit is for a length, or degrees for an angle.
fn factor(s: &mut Step<'_, '_>, this: Ref<Object>, unit: Unit) -> Early<f64> {
    let Some(relative) = unit.relative() else {
        return Ok(unit.factor().expect("one or the other"));
    };
    let found = match place(s.mem, this) {
        Some((element, name)) => svg_length::basis(s, element, name, relative)?,
        None => None,
    };
    found.ok_or_else(|| {
        let why = "Could not resolve relative length.";
        exception::next(s, "NotSupportedError", why)
    })
}

/// What a length or an angle says that it is. Chrome 159 has a length in the range of those of CSS.
fn own_value(s: &mut Step<'_, '_>, this: Ref<Object>) -> Early<f64> {
    let values = load_of(s.interpreter.store, s.mem, this);
    let v = narrowed(values.numbers[0] * factor(s, this, values.unit)?);
    Ok(match home_of(s.mem, this) {
        Home::SVGLength => v.clamp(-33_554_430.0, 33_554_428.0),
        _ => v,
    })
}

/// Gives `this` a unit, and the number of it that is so much.
fn set_quantity(s: &mut Step<'_, '_>, now: f64, unit: Unit) -> Next {
    // Chrome 159 writes none of the units of a container.
    let unit = match unit {
        Unit::Cqw | Unit::Cqh | Unit::Cqi | Unit::Cqb => Unit::Number,
        unit => unit,
    };
    let this = s.this_node();
    let factor = need!(factor(s, this, unit));
    let mut values = load_of(s.interpreter.store, s.mem, this);
    values.numbers[0] = match factor {
        0.0 => 0.0,
        factor => narrowed(now / factor),
    };
    values.unit = unit;
    save_of(s.interpreter, s.mem, this, &values);
    Next::Return(Value::UNDEFINED)
}

/// A number as one of 32 bits, of which the greatest stands for those that are greater, as in Chrome 159.
fn narrowed(v: f64) -> f64 {
    f64::from((v as f32).clamp(f32::MIN, f32::MAX))
}

/// Of SVGLength and of SVGAngle.
pub const QUANTITY: &[Built] = &[
    does("unitType", |call| {
        let this = call.this_node();
        let home = home_of(call.mem, this);
        Ok(Value::int(load(call, this).unit.number(home)))
    }),
    attribute_of_steps(
        "value",
        |s| {
            let this = s.this_node();
            Next::Return(Value::number(need!(own_value(s, this))))
        },
        |s| {
            let this = s.this_node();
            if cell(s.mem, this, FIXED) == Value::TRUE {
                let [name, why] = IS_FIXED;
                return exception::next(s, name, why);
            }
            let given = s.given(0).as_number().expect("a number");
            let unit = load_of(s.interpreter.store, s.mem, this).unit;
            set_quantity(s, given, unit)
        },
    ),
    attribute(
        "valueInSpecifiedUnits",
        |call| {
            let this = call.this_node();
            Ok(Value::number(load(call, this).numbers[0]))
        },
        |call| {
            let given = number(call, 0);
            edit(call, |values| values.numbers[0] = given)
        },
    ),
    attribute(
        "valueAsString",
        |call| {
            let this = call.this_node();
            let shown = written(home_of(call.mem, this), &load(call, this));
            Ok(text::of_str(call.mem, &shown))
        },
        |call| {
            is_fixed(call)?;
            let home = home_of(call.mem, call.this_node());
            let given = call
                .text_of(0)
                .map_or(String::new(), |text| text.to_string());
            let Some(read) = read_whole(home, &given) else {
                let why = format!("The value provided ('{given}') is invalid.");
                return Err(exception::throw(call, "SyntaxError", &why));
            };
            edit(call, |values| *values = read)
        },
    ),
    does("newValueSpecifiedUnits", |call| {
        let (unit, given) = (unit_given(call)?, number(call, 1));
        edit(call, |values| {
            values.numbers[0] = given;
            values.unit = unit;
        })
    }),
    steps("convertToSpecifiedUnits", 0, |s| {
        let this = s.this_node();
        if cell(s.mem, this, FIXED) == Value::TRUE {
            let [name, why] = IS_FIXED;
            return exception::next(s, name, why);
        }
        let given = s.given(0).as_number().expect("a number");
        let Some(unit) = Unit::numbered(home_of(s.mem, this), given) else {
            return exception::next(s, "NotSupportedError", &no_unit(given));
        };
        let now = need!(own_value(s, this));
        set_quantity(s, now, unit)
    }),
];

fn unit_given(call: &mut Call<'_, '_>) -> Result<Unit, Stop> {
    is_fixed(call)?;
    let (home, given) = (home_of(call.mem, call.this_node()), number(call, 0));
    Unit::numbered(home, given)
        .ok_or_else(|| exception::throw(call, "NotSupportedError", &no_unit(given)))
}

fn no_unit(given: f64) -> String {
    format!("Cannot set value with unknown or invalid units ({given}).")
}

pub const RATIO: &[Built] = &[
    attribute(
        "align",
        |call| {
            let this = call.this_node();
            Ok(Value::number(load(call, this).numbers[0]))
        },
        |call| ratio(call, 0, 10.0, "The alignment provided is invalid."),
    ),
    attribute(
        "meetOrSlice",
        |call| {
            let this = call.this_node();
            Ok(Value::number(load(call, this).numbers[1]))
        },
        |call| ratio(call, 1, 2.0, "The meetOrSlice provided is invalid."),
    ),
];

fn ratio(call: &mut Call<'_, '_>, place: usize, most: f64, why: &str) -> Result<Value, Stop> {
    let given = number(call, 0);
    is_fixed(call)?;
    if given < 1.0 || given > most {
        return Err(exception::throw(call, "NotSupportedError", why));
    }
    edit(call, |values| values.numbers[place] = given)
}

pub const TRANSFORM: &[Built] = &[
    does("type", |call| {
        let this = call.this_node();
        Ok(Value::number(load(call, this).numbers[0]))
    }),
    does("angle", |call| {
        let this = call.this_node();
        Ok(Value::number(load(call, this).numbers[1]))
    }),
    does("matrix", |call| {
        let this = call.this_node();
        let state = [
            Value::object(this),
            Value::HOLE,
            cell(call.mem, this, FIXED),
        ];
        let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
        Ok(same(
            interpreter,
            mem,
            this,
            "matrix",
            Home::SVGMatrix,
            state,
            &[],
        ))
    }),
    does("setMatrix", |call| {
        let matrix = matrix_given(call);
        edit(call, |values| *values = transform(1, 0.0, [0.0; 2], matrix))
    }),
    does("setTranslate", |call| {
        let given = translated(number(call, 0), number(call, 1));
        edit(call, |values| *values = given)
    }),
    does("setScale", |call| {
        let given = scaled(number(call, 0), number(call, 1));
        edit(call, |values| *values = given)
    }),
    does("setRotate", |call| {
        let given = rotated(number(call, 0), number(call, 1), number(call, 2));
        edit(call, |values| *values = given)
    }),
    does("setSkewX", |call| {
        let given = skewed(number(call, 0), true);
        edit(call, |values| *values = given)
    }),
    does("setSkewY", |call| {
        let given = skewed(number(call, 0), false);
        edit(call, |values| *values = given)
    }),
];

/// A DOMMatrix2DInit: geometry-1 §6.1 "validate and fixup (2D)", whose members lie in the order of their names.
fn matrix_given(call: &Call<'_, '_>) -> Matrix {
    let mut matrix = SAME;
    for (i, number) in matrix.iter_mut().enumerate() {
        let (short, long) = (
            call.given_field(0, i as u32),
            call.given_field(0, i as u32 + 6),
        );
        if let Some(given) = short.as_number().or(long.as_number()) {
            *number = given;
        }
    }
    matrix
}

// The lists.

/// The items of a list as its attribute has them now.
fn items(interpreter: &mut Interpreter<'_>, mem: &mut Mem, list: Ref<Object>) -> Ref<Row> {
    let store = interpreter.store;
    let home = home_of(mem, list);
    let element = cell(mem, list, OWNER)
        .as_object()
        .expect("a list is of an element");
    let name = Name(cell(mem, list, ATTRIBUTE).as_name().expect("its attribute"));
    let is_animated = cell(mem, list, FIXED) == Value::TRUE;
    let given = text_in(store, mem, element, name, is_animated);
    let given = given.unwrap_or(Value::name(Name::EMPTY.0));
    let (seen, held) = (cell(mem, list, SEEN), cell(mem, list, ITEMS));
    let is_same = |a: Value, b: Value| a == b || string(store, mem, a) == string(store, mem, b);
    if held != Value::HOLE && is_same(seen, given) {
        return Row::at(held);
    }
    if held != Value::HOLE {
        leave(mem, Row::at(held));
    }
    let written = string(store, mem, given);
    let made: Vec<Value> = match item(home) {
        None => {
            let is_between =
                |c: char| is_space(c) || c == ',' && name == store.name("systemLanguage");
            let words = written.split(is_between).filter(|word| !word.is_empty());
            words.map(|word| Value::name(store.name(word).0)).collect()
        }
        Some(of) => {
            let mut all = Vec::new();
            let mut at = Reader(written.trim_matches(is_space));
            while !at.0.is_empty() {
                let Some(values) = read(of, &mut at) else {
                    // An error leaves nothing of a transform, and of the others what stands before it.
                    if home == Home::SVGTransformList {
                        all.clear();
                    }
                    break;
                };
                all.push(values);
                at.separator();
            }
            let own = Value::object(list);
            let make = |values: &Values| free(interpreter, mem, of, own, values);
            all.iter().map(make).map(Value::object).collect()
        }
    };
    let cells = List::default().extend(mem, made);
    let row = Row::of(mem, cells);
    set_cell(mem, list, SEEN, given);
    set_cell(mem, list, ITEMS, Row::value(row));
    row
}

/// Items that a list has no more are of nobody.
fn leave(mem: &mut Mem, items: Ref<Row>) {
    let cells = *mem.get(items).cells;
    for i in 0..cells.len() {
        if let Some(r) = cells.get(mem, i).and_then(ObjectValue::as_object) {
            set_cell(mem, r, OWNER, Value::HOLE);
        }
    }
}

fn write_list(call: &mut Call<'_, '_>, list: Ref<Object>) {
    write_list_of(call.interpreter, call.mem, list);
}

fn write_list_of(interpreter: &mut Interpreter<'_>, mem: &mut Mem, list: Ref<Object>) {
    let store = interpreter.store;
    let (element, name) = place(mem, list).expect("a list is of an element");
    let cells = *mem.get(Row::at(cell(mem, list, ITEMS))).cells;
    let mut all = Vec::new();
    for i in 0..cells.len() {
        let v = cells.get(mem, i).expect("inside the list");
        all.push(match v.as_object() {
            Some(r) => {
                let values = load_of(store, mem, r);
                written(home_of(mem, r), &values)
            }
            None => string(store, mem, v),
        });
    }
    let between = if name == store.name("systemLanguage") {
        ","
    } else {
        " "
    };
    let whole = all.join(between);
    set_cell(mem, list, SEEN, Value::name(store.name(&whole).0));
    write_of(interpreter, mem, element, name, &whole);
}

/// The element and the attribute that an object is of, by itself or by its list.
fn place(mem: &Mem, r: Ref<Object>) -> Option<(Ref<Node>, Name)> {
    let mut of = r;
    loop {
        let owner = cell(mem, of, OWNER).as_object()?;
        if mem.get(owner).is_node() {
            let name = cell(mem, of, ATTRIBUTE).as_name().expect("its attribute");
            return Some((owner, Name(name)));
        }
        of = owner;
    }
}

pub fn count(interpreter: &mut Interpreter<'_>, mem: &mut Mem, list: Ref<Object>) -> u32 {
    let items = items(interpreter, mem, list);
    mem.get(items).cells.len()
}

pub fn at(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    list: Ref<Object>,
    index: u32,
) -> Option<Value> {
    let items = items(interpreter, mem, list);
    mem.get(items).cells.get(mem, index)
}

fn own_items(call: &mut Call<'_, '_>) -> Vec<Value> {
    let list = call.this_node();
    let items = items(call.interpreter, call.mem, list);
    let cells = *call.mem.get(items).cells;
    (0..cells.len())
        .filter_map(|i| cells.get(call.mem, i))
        .collect()
}

fn index(call: &mut Call<'_, '_>, i: usize, is_strict: bool) -> Result<usize, Stop> {
    let (given, count) = (number(call, i), own_items(call).len());
    if given < count as f64 {
        return Ok(given as usize);
    }
    let than = if is_strict {
        "greater than or equal to"
    } else {
        "greater than"
    };
    let why = format!("The index provided ({given}) is {than} the maximum bound ({count}).");
    Err(exception::throw(call, "IndexSizeError", &why))
}

/// The argument as an item of `this`: what it has is the item's from here on, or a copy where it is another list's or attribute's.
/// The object is a new one, as in Chrome 159.
fn copied(call: &mut Call<'_, '_>) -> Value {
    let list = call.this_node();
    let given = call.given(0);
    let Some(of) = item(home_of(call.mem, list)) else {
        return given;
    };
    let own = Value::object(list);
    let given = given.as_object().expect("an item");
    if cell(call.mem, given, OWNER) == Value::HOLE {
        set_cell(call.mem, given, OWNER, own);
        let state = platform::state(call.mem, given);
        return Value::object(platform::make(call.interpreter, call.mem, of, state));
    }
    let values = load(call, given);
    Value::object(free(call.interpreter, call.mem, of, own, &values))
}

/// Gives the list these items, and the attribute their text.
fn keep(call: &mut Call<'_, '_>, all: Vec<Value>) {
    let list = call.this_node();
    let old = items(call.interpreter, call.mem, list);
    let cells = *call.mem.get(old).cells;
    for i in 0..cells.len() {
        let v = cells.get(call.mem, i).expect("inside the list");
        if let Some(r) = v.as_object().filter(|_| !all.contains(&v)) {
            set_cell(call.mem, r, OWNER, Value::HOLE);
        }
    }
    let cells = List::default().extend(call.mem, all);
    call.mem.edit(old).cells = cells;
    write_list(call, list);
}

/// Of each list.
pub const LIST: &[Built] = &[
    does("length", |call| {
        Ok(Value::int(own_items(call).len() as i32))
    }),
    does("numberOfItems", |call| {
        Ok(Value::int(own_items(call).len() as i32))
    }),
    does("getItem", |call| {
        let place = index(call, 0, false)?;
        Ok(own_items(call)[place])
    }),
    does("clear", |call| {
        is_fixed(call)?;
        keep(call, Vec::new());
        Ok(Value::UNDEFINED)
    }),
    does("initialize", |call| {
        is_fixed(call)?;
        let new = copied(call);
        keep(call, vec![new]);
        Ok(new)
    }),
    does("appendItem", |call| {
        is_fixed(call)?;
        let (mut all, new) = (own_items(call), copied(call));
        all.push(new);
        keep(call, all);
        Ok(new)
    }),
    does("insertItemBefore", |call| {
        is_fixed(call)?;
        let (mut all, new) = (own_items(call), copied(call));
        let place = (number(call, 1) as usize).min(all.len());
        all.insert(place, new);
        keep(call, all);
        Ok(new)
    }),
    does("replaceItem", |call| {
        is_fixed(call)?;
        let place = index(call, 1, true)?;
        replace(call, place)
    }),
    does("removeItem", |call| {
        is_fixed(call)?;
        let place = index(call, 0, true)?;
        let mut all = own_items(call);
        let gone = all.remove(place);
        keep(call, all);
        Ok(gone)
    }),
];

fn replace(call: &mut Call<'_, '_>, place: usize) -> Result<Value, Stop> {
    let (mut all, new) = (own_items(call), copied(call));
    all[place] = new;
    keep(call, all);
    Ok(new)
}

/// `list[index] = value`, the value in `C` of the machine.
pub fn put(s: &mut Step<'_, '_>, list: Ref<Object>, index: u32) -> Next {
    let (home, given) = (home_of(s.mem, list), s.at(C));
    let of = item(home);
    let is_one = |of: Home| {
        let is_it = |r: Ref<Object>| platform::implements(s.interpreter.store, s.mem, r, of);
        given.as_object().is_some_and(is_it)
    };
    if let Some(of) = of.filter(|of| !is_one(*of)) {
        let (list, of) = (home.interface().name, of.interface().name);
        let why = format!(
            "Failed to set an indexed property [{index}] on '{list}': parameter 2 is not of type '{of}'."
        );
        return s.type_error(&why);
    }
    if of.is_none() && !text::is_text(given) {
        return convert::text_in(s, C, 1);
    }
    let arguments = [given];
    let mut call = Call {
        interpreter: s.interpreter,
        mem: s.mem,
        this: Value::object(list),
        arguments: &arguments,
        new_target: Value::UNDEFINED,
        callee: list,
        with: Value::HOLE,
    };
    if (index as usize) < own_items(&mut call).len()
        && let Err(stop) = replace(&mut call, index as usize)
    {
        return crate::member::next(stop);
    }
    Next::Return(Value::UNDEFINED)
}

pub const TRANSFORMS: &[Built] = &[
    does("consolidate", |call| {
        is_fixed(call)?;
        let (list, all) = (call.this_node(), own_items(call));
        if all.is_empty() {
            return Ok(Value::NULL);
        }
        let mut whole = SAME;
        for v in &all {
            let values = load(call, v.as_object().expect("a transform"));
            whole = times(whole, matrix_of(&values));
        }
        // Chrome 159 leaves the attribute's text as it is.
        let values = transform(1, 0.0, [0.0; 2], whole);
        let own = Value::object(list);
        let new = free(call.interpreter, call.mem, Home::SVGTransform, own, &values);
        let held = items(call.interpreter, call.mem, list);
        leave(call.mem, held);
        let cells = List::default().extend(call.mem, [Value::object(new)]);
        call.mem.edit(held).cells = cells;
        Ok(Value::object(new))
    }),
    does("createSVGTransformFromMatrix", from_matrix),
];

fn from_matrix(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let matrix = matrix_given(call);
    Ok(new(
        call,
        Home::SVGTransform,
        &transform(1, 0.0, [0.0; 2], matrix),
    ))
}

// The elements.

/// The next element above, of one of these names.
fn above(call: &Call<'_, '_>, names: &[&str]) -> Ref<Node> {
    let (mem, store) = (&*call.mem, call.interpreter.store);
    let names: Vec<QName> = names
        .iter()
        .map(|name| QName::svg(store.name(name)))
        .collect();
    let up = |r: &Ref<Node>| mem.get(*r).parent().some();
    let mut all = std::iter::successors(up(&call.this_node()), up);
    all.find(|r| names.contains(&mem.get(*r).name()))
        .unwrap_or(Ref::NONE)
}

/// SVG 2 §8.1: the elements that establish a viewport.
const VIEWPORTS: &[&str] = &["svg", "symbol", "image", "foreignObject"];

pub const ELEMENT: &[Built] = &[
    does("ownerSVGElement", |call| Ok(or_null(above(call, &["svg"])))),
    does("viewportElement", |call| {
        Ok(or_null(above(call, VIEWPORTS)))
    }),
];

pub const GRAPHICS: &[Built] = &[
    does("nearestViewportElement", |call| {
        Ok(or_null(above(call, VIEWPORTS)))
    }),
    does("farthestViewportElement", |call| {
        let (mem, svg) = (&*call.mem, QName::svg(call.interpreter.store.name("svg")));
        let up = |r: &Ref<Node>| mem.get(*r).parent().some();
        let all = std::iter::successors(up(&call.this_node()), up);
        let last = all.filter(|r| mem.get(*r).name() == svg).last();
        Ok(or_null(last.unwrap_or(Ref::NONE)))
    }),
];

pub const ROOT: &[Built] = &[
    does("createSVGNumber", |call| {
        Ok(new(call, Home::SVGNumber, &Values::default()))
    }),
    does("createSVGLength", |call| {
        Ok(new(call, Home::SVGLength, &Values::default()))
    }),
    does("createSVGAngle", |call| {
        Ok(new(call, Home::SVGAngle, &Values::default()))
    }),
    does("createSVGPoint", |call| {
        Ok(new(call, Home::SVGPoint, &Values::default()))
    }),
    does("createSVGRect", |call| {
        Ok(new(call, Home::SVGRect, &Values::default()))
    }),
    does("createSVGMatrix", |call| {
        Ok(new(call, Home::SVGMatrix, &of_numbers(&SAME)))
    }),
    does("createSVGTransform", |call| {
        Ok(new(
            call,
            Home::SVGTransform,
            &transform(1, 0.0, [0.0; 2], SAME),
        ))
    }),
    does("createSVGTransformFromMatrix", from_matrix),
    // SVG 2 §5.11: only of the root of an SVG document it is another, and setting it does nothing.
    attribute(
        "currentScale",
        |_| Ok(Value::int(1)),
        |_| Ok(Value::UNDEFINED),
    ),
    does("currentTranslate", |call| {
        let this = call.this_node();
        let zeros = vec![Value::int(0); COUNT + 1];
        let state = [Value::HOLE, Value::HOLE, Value::FALSE];
        let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
        let home = Home::SVGPoint;
        Ok(same(
            interpreter,
            mem,
            this,
            "currentTranslate",
            home,
            state,
            &zeros,
        ))
    }),
    // SVG 2 §5.13.2: nothing is suspended, and these are there for pages that ask for it.
    does("suspendRedraw", |_| Ok(Value::int(1))),
    does("unsuspendRedraw", |_| Ok(Value::UNDEFINED)),
    does("unsuspendRedrawAll", |_| Ok(Value::UNDEFINED)),
    does("forceRedraw", |_| Ok(Value::UNDEFINED)),
];

pub const MARKER: &[Built] = &[
    does("setOrientToAuto", |call| {
        let (this, name) = (call.this_node(), call.interpreter.store.name("orient"));
        write(call, this, name, "auto");
        Ok(Value::UNDEFINED)
    }),
    does("setOrientToAngle", |call| {
        let (this, given) = (call.this_node(), call.given_node(0));
        let shown = written(Home::SVGAngle, &load(call, given));
        let name = call.interpreter.store.name("orient");
        write(call, this, name, &shown);
        Ok(Value::UNDEFINED)
    }),
];

pub const LINK: &[Built] = &[attribute(
    "referrerPolicy",
    |call| {
        let (this, store) = (call.this_node(), call.interpreter.store);
        let known = [
            "no-referrer",
            "no-referrer-when-downgrade",
            "same-origin",
            "origin",
            "strict-origin",
            "origin-when-cross-origin",
            "strict-origin-when-cross-origin",
            "unsafe-url",
        ];
        let given = attributes::get(call.mem, this, QName::plain(store.name("referrerpolicy")));
        let given = given.map(|given| string(store, call.mem, given).to_ascii_lowercase());
        let found = known
            .into_iter()
            .find(|word| Some(*word) == given.as_deref());
        Ok(Value::name(store.name(found.unwrap_or("")).0))
    },
    |call| {
        let (this, given) = (call.this_node(), call.given(0));
        let name = QName::plain(call.interpreter.store.name("referrerpolicy"));
        crate::element::change(call, this, name, Some(given));
        Ok(Value::UNDEFINED)
    },
)];
