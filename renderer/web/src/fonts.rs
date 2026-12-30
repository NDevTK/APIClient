//! css-font-loading-3: the FontFace interface, and the FontFaceSet that is a document's `fonts`.
//!
//! The set begins with a face for each `@font-face` rule of the document (§3.4 "CSS-connected"), which a text of the page has asked for
//! that is written in it (css-fonts-4 §4.6), and that is there for layout from its answer on.
//!
//! Residual. Not covered: `local()`, `font-display`, of whose times Chrome shows another font behind, and `size-adjust` with the other
//! descriptors that change a font's measures. The next diffs build: the machine's fonts by their full names; the block and the swap
//! period as times of the page; and the measures in `PageFace`. Absence shows as: a text that has its fallback's shape from the first
//! moment on, and one that moves its neighbours as its own font comes.

use crate::address::{self, Resolved};
use crate::body;
use crate::given::Given;
use crate::member::{Built, NEW, attribute, does, thread, web};
use crate::picker;
use crate::request::{self, How, Request, Use};
use crate::{event, exception, platform, sheets, target, tasks, window, worker};
use crypto::digest::EvpMd;
use encoding::Encoding;
use renderer_base::Text;
use renderer_base::hash::Seeded;
use renderer_css::block::Of;
use renderer_css::rules::Rules;
use renderer_css::serialize;
use renderer_css::token::Source;
use renderer_css::tokenizer::unicode_range;
use renderer_css::value::Item;
use renderer_dom::node::{Changes, Node};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::bytes::{Bytes, Window};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::object::{Class, Object, ObjectValue, Row, tag};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_layout::style::{Float, PageFace, PageFaces};
use std::collections::HashMap;
use std::sync::{Arc, PoisonError};

record! {
    pub struct Face = 120 {
        /// A `Status`.
        status: u16,
        /// 1 once it is in the document's set.
        is_in: u32,
        object: Value,
        /// What its attributes say, by the places of `NAMES`.
        texts: List<Value>,
        /// Its `src`, a text, or a hole for one that was made of its bytes.
        source: Value,
        /// "[[FontStatusPromise]]".
        loaded: Value,
        /// Which part of the source is asked for.
        place: u32,
        /// The number of its bytes for `Faces::own`, in two halves, 0 before they are there.
        number: [u32; 2],
        /// The number of the encoding of the sheet, and 0 for UTF-8 of one that a script made.
        encoding: u32,
        /// The bytes, once they are there, or a hole.
        bytes: Value,
        /// Of one that a rule has: what tells that rule from others, else a hole. The rule's sheet, and what that has for its base.
        rule: Value,
        sheet: Ref<Request>,
        base: Value,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
enum Status {
    Unloaded,
    Loading,
    Loaded,
    Error,
}

const STATUS: [&str; 4] = ["unloaded", "loading", "loaded", "error"];

record! {
    /// §3 The FontFaceSet Interface.
    pub struct FaceSet = 121 {
        /// 1 while its "status" is "loading".
        is_loading: u16,
        gap: u32,
        object: Value,
        faces: List<Value>,
        /// "[[LoadingFonts]]", "[[LoadedFonts]]" and "[[FailedFonts]]".
        loading: List<Value>,
        loaded: List<Value>,
        failed: List<Value>,
        /// "[[ReadyPromise]]", and whether it is fulfilled.
        ready: Value,
        /// What load() waits for: `Row`s of a promise and faces.
        waits: List<Value>,
        is_ready: u32,
        gap2: u32,
    }
}

/// The attributes of a FontFace that are descriptors, the family first, with what each is where nothing was said, and the names of
/// the dictionary's members in their order.
const NAMES: [(&str, &str); 14] = [
    ("family", ""),
    ("ascentOverride", "normal"),
    ("descentOverride", "normal"),
    ("display", "auto"),
    ("featureSettings", "normal"),
    ("lineGapOverride", "normal"),
    ("sizeAdjust", "100%"),
    ("stretch", "normal"),
    ("style", "normal"),
    ("unicodeRange", "U+0-10FFFF"),
    ("variant", "normal"),
    ("variationSettings", "normal"),
    ("weight", "normal"),
    ("width", "normal"),
];

fn place(name: &str) -> usize {
    let name = if name == "width" { "stretch" } else { name };
    let place = NAMES.iter().position(|of| of.0 == name);
    place.expect("a descriptor of a face")
}

/// The value of a property as it is written back, or none if the text is none of it or a keyword of all properties.
pub fn property(store: &Store, name: &str, given: &str) -> Option<String> {
    const WIDE: [&str; 5] = ["inherit", "initial", "unset", "revert", "revert-layer"];
    let given = given.trim();
    let is_wide = WIDE.iter().any(|word| word.eq_ignore_ascii_case(given));
    if is_wide || given.contains([';', '!', '{', '}']) {
        return None;
    }
    let block = renderer_css::block::read(store, &Text::from(&*format!("{name}:{given}")), false);
    // css-values-5 §7: what waits for a substitution, of which no element is here.
    let waits = |item: &Item| matches!(item, Item::Tokens(_) | Item::Shorthand(..));
    if block.values.items.iter().any(waits) {
        return None;
    }
    let units: Vec<u16> = name.encode_utf16().collect();
    let of = Of::named(store, &units).expect("a property");
    let text = String::from_utf16_lossy(&block.text(store, of));
    (!text.is_empty()).then_some(text)
}

fn percentage(given: &str) -> Option<String> {
    let number = given.trim().strip_suffix('%')?;
    let number: f64 = number.parse().ok().filter(|number| *number >= 0.0)?;
    Some(format!("{number}%"))
}

/// css-fonts-4 §4.5 `unicode-range`: the ranges, each of its ends.
fn ranges(given: &str) -> Option<Vec<(u32, u32)>> {
    let range = |part: &str| {
        let units: Vec<u16> = part.trim().encode_utf16().collect();
        let source = Source { units: &units[..] };
        let (start, end, at) = unicode_range(source, 0)?;
        (at == units.len() && start <= end && end <= 0x10FFFF).then_some((start, end))
    };
    given.split(',').map(range).collect()
}

/// css-fonts-4 §4.2 `font-family` as a descriptor, which takes any text that a script gives.
fn family(given: &Text) -> Vec<u16> {
    let units: Vec<u16> = given.units().collect();
    let mut out = Vec::new();
    let name = given.to_string();
    let mut characters = name.chars();
    let is_start = |c: char| c.is_ascii_alphabetic() || c == '_' || !c.is_ascii();
    let is_name = characters.next().is_some_and(is_start)
        && characters.all(|c| is_start(c) || c.is_ascii_digit() || c == '-');
    match is_name {
        true => out.extend(units),
        false => serialize::string(units.into_iter(), &mut out),
    }
    out
}

/// The descriptor's text as the attribute gives it, or none where the text is none of its grammar.
fn descriptor(store: &Store, name: &str, given: &str) -> Option<String> {
    let of_two = |property_name: &str, takes: &dyn Fn(&str) -> bool| {
        let parts: Vec<&str> = given.split_whitespace().collect();
        if !matches!(parts.len(), 1 | 2) || !parts.iter().all(|part| takes(part)) {
            return None;
        }
        let parts = parts
            .iter()
            .map(|part| property(store, property_name, part));
        Some(parts.collect::<Option<Vec<_>>>()?.join(" "))
    };
    match name {
        "weight" => {
            let is_absolute = |part: &str| !matches!(part, "bolder" | "lighter");
            of_two("font-weight", &is_absolute)
        }
        "stretch" | "width" => of_two("font-stretch", &|_| true),
        "style" => property(store, "font-style", given),
        "variant" => property(store, "font-variant", given),
        "featureSettings" => property(store, "font-feature-settings", given),
        "variationSettings" => property(store, "font-variation-settings", given),
        "display" => {
            let given = given.trim().to_ascii_lowercase();
            let words = ["auto", "block", "swap", "fallback", "optional"];
            words.contains(&given.as_str()).then_some(given)
        }
        "unicodeRange" => {
            let write = |(start, end): (u32, u32)| match start == end {
                true => format!("U+{start:X}"),
                false => format!("U+{start:X}-{end:X}"),
            };
            let ranges: Vec<String> = ranges(given)?.into_iter().map(write).collect();
            Some(ranges.join(", "))
        }
        "sizeAdjust" => percentage(given),
        _ if given.trim().eq_ignore_ascii_case("normal") => Some("normal".to_owned()),
        _ => percentage(given),
    }
}

/// The same as descriptors of a rule.
const DESCRIPTORS_OF_RULES: [&str; 14] = [
    "font-family",
    "ascent-override",
    "descent-override",
    "font-display",
    "font-feature-settings",
    "line-gap-override",
    "size-adjust",
    "font-stretch",
    "font-style",
    "unicode-range",
    "font-variant",
    "font-variation-settings",
    "font-weight",
    "font-width",
];

/// One part of a `src`: css-fonts-4 §4.3. Of one in a format that Chrome does not have there is none.
enum Part {
    Url(String),
    Local,
}

/// §4.3.2: whether a font may be had whose address has this behind it.
fn is_known(behind: &str) -> bool {
    const FORMATS: [&str; 10] = [
        "collection",
        "opentype",
        "truetype",
        "truetype-aat",
        "woff",
        "woff2",
        "opentype-variations",
        "truetype-variations",
        "woff-variations",
        "woff2-variations",
    ];
    let behind = behind
        .trim_start_matches([')', '"', '\'', ' '])
        .trim_start();
    let Some(format) = behind.strip_prefix("format(") else {
        return true;
    };
    let format = format.split(')').next().unwrap_or("").trim();
    let format = format.trim_matches(['"', '\'']).to_ascii_lowercase();
    FORMATS.contains(&format.as_str())
}

/// The parts of a `src`, or none if it has none: one that is wrong is passed over.
fn parts(given: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut rest = given.trim();
    while !rest.is_empty() {
        let lower = rest.to_ascii_lowercase();
        let (is_url, begin) = match () {
            _ if lower.starts_with("url(") => (true, 4),
            _ if lower.starts_with("local(") => (false, 6),
            _ => {
                let Some((_, behind)) = rest.split_once(',') else {
                    break;
                };
                rest = behind.trim_start();
                continue;
            }
        };
        let inner = rest[begin..].trim_start();
        let quote = inner.chars().next().filter(|c| matches!(c, '"' | '\''));
        let (text, behind) = match quote {
            Some(quote) => inner[1..].split_once(quote).unwrap_or((&inner[1..], "")),
            None => inner.split_once(')').map_or((inner, ""), |(text, _)| {
                (text.trim_end(), &inner[text.len()..])
            }),
        };
        if !text.is_empty() && (!is_url || is_known(behind)) {
            parts.push(match is_url {
                true => Part::Url(text.replace('\\', "")),
                false => Part::Local,
            });
        }
        // What follows says a format, up to the comma behind it.
        let mut depth = 0;
        let end = behind.char_indices().position(|(_, c)| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            c == ',' && depth <= 0
        });
        let end = end.and_then(|at| behind.char_indices().nth(at));
        rest = end.map_or("", |(at, _)| behind[at + 1..].trim_start());
    }
    parts
}

/// Whether bytes begin as a file of a font does.
fn is_font(first: [u8; 4], length: u32) -> bool {
    let known = [
        *b"wOF2",
        *b"wOFF",
        *b"OTTO",
        *b"true",
        *b"ttcf",
        [0, 1, 0, 0],
    ];
    length >= 12 && known.contains(&first)
}

/// Whether the reply has a font for its body.
pub fn is_one(store: &Store, mem: &Mem, answer: Value) -> bool {
    let body = mem.get(body::of(answer)).body;
    let length = text::len(store, mem, body);
    let mut first = [0; 4];
    text::read(store, mem, body, 0, &mut first[..length.min(4) as usize]);
    is_font(first.map(|unit| unit as u8), length)
}

fn face_of(v: Value) -> Ref<Face> {
    let face = v.as_handle::<{ tag::STATE }, Face>();
    face.expect("a face")
}

fn face_value(r: Ref<Face>) -> Value {
    Value::handle::<{ tag::STATE }, _>(r)
}

fn this_face(call: &Call<'_, '_>) -> Ref<Face> {
    face_of(platform::state(call.mem, call.this_node()))
}

fn word(interpreter: &Interpreter<'_>, word: &str) -> Value {
    Value::name(interpreter.store.name(word).0)
}

/// §2.1 The Constructor.
fn new_face(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let store: &Store = call.interpreter.store;
    let mut wrong = None;
    let mut texts = List::default();
    for (i, (name, first)) in NAMES.iter().enumerate() {
        let given = match i {
            0 => {
                let given = text::whole(store, call.mem, call.given(0));
                let family = text::of_units(call.mem, &family(&given));
                texts = texts.push(call.mem, family);
                continue;
            }
            i => call.given_field(2, i as u32 - 1),
        };
        let given_width = given != Value::HOLE;
        let given = given_width.then(|| text::whole(store, call.mem, given).to_string());
        let text = given
            .as_ref()
            .and_then(|given| descriptor(store, name, given));
        if text.is_none()
            && let Some(given) = given
        {
            wrong = wrong.or(Some(format!(
                "Failed to set '{given}' as a property value."
            )));
        }
        let text = text::of_str(call.mem, text.as_deref().unwrap_or(first));
        if *name != "width" {
            texts = texts.push(call.mem, text);
        } else if given_width {
            texts.set(call.mem, place(name) as u32, text);
        }
    }
    let source = call.given(1);
    let mut status = Status::Unloaded;
    let mut own: Vec<u8> = Vec::new();
    let mut kept = Value::HOLE;
    if text::is_text(source) {
        let given = text::whole(store, call.mem, source).to_string();
        if parts(&given).is_empty() {
            let why =
                format!("The source provided ('{given}') could not be parsed as a value list.");
            wrong = wrong.or(Some(why));
        }
        kept = source;
    } else {
        let r = source.as_object().expect("a buffer or a view");
        let (bytes, from, length) = match call.mem.get(r).is(Class::Buffer) {
            true => {
                let bytes = Bytes::at(call.mem, r);
                (bytes, 0, call.mem.get(bytes).length())
            }
            false => {
                let window = Window::of(call.mem, r);
                let length = window.now(call.mem).unwrap_or(0) * window.element.size();
                (Bytes::at(call.mem, window.buffer), window.offset, length)
            }
        };
        let byte = |i| match i < length {
            true => Bytes::read(call.mem, bytes, from + i, 1) as u8,
            false => 0,
        };
        if is_font([0, 1, 2, 3].map(byte), length) {
            status = Status::Loaded;
            own = (0..length).map(byte).collect();
        } else {
            wrong = wrong.or(Some("Invalid font data in ArrayBuffer.".to_owned()));
        }
    }
    // Nobody hears of its rejection who did not ask for it.
    let promise = call.interpreter.new_promise(call.mem);
    call.interpreter.be_quiet(call.mem, promise);
    let (r, face) = call.mem.make::<Face>(0);
    (face.texts, face.source, face.loaded) = (texts, kept, promise);
    (face.bytes, face.rule, face.base) = (Value::HOLE, Value::HOLE, Value::HOLE);
    face.status = status as u16;
    let object = platform::make(call.interpreter, call.mem, Home::FontFace, face_value(r));
    call.mem.edit(r).object = Value::object(object);
    if !own.is_empty() {
        let kept = text::of_latin1(call.mem, &own);
        let of = call.mem.edit(r);
        (of.bytes, of.number) = (kept, number(&own));
    }
    if let Some(why) = wrong {
        call.mem.edit(r).status = Status::Error as u16;
        let error = exception::object(call.interpreter, call.mem, "SyntaxError", &why);
        call.interpreter
            .reject(call.mem, promise, Value::object(error));
    } else if status == Status::Loaded {
        let given = [promise, Value::object(object), Value::FALSE];
        call.interpreter
            .queue_machine(call.mem, Machine::Settle, given);
    }
    platform::made(call, object)
}

fn text_at<const PLACE: usize>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let texts = *call.mem.get(this_face(call)).texts;
    Ok(texts
        .get(call.mem, PLACE as u32)
        .expect("a text for each descriptor"))
}

fn set_text<const PLACE: usize>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let store: &Store = call.interpreter.store;
    let (r, given) = (this_face(call), text::whole(store, call.mem, call.given(0)));
    let new = if PLACE == 0 {
        text::of_units(call.mem, &family(&given))
    } else {
        let given = given.to_string();
        let Some(new) = descriptor(store, NAMES[PLACE].0, &given) else {
            let why = format!("Failed to set '{given}' as a property value.");
            return Err(exception::throw(call, "SyntaxError", &why));
        };
        text::of_str(call.mem, &new)
    };
    let texts = *call.mem.get(r).texts;
    texts.set(call.mem, PLACE as u32, new);
    Ok(Value::UNDEFINED)
}

macro_rules! descriptors {
    ($($name:literal = $place:literal,)*) => {
        &[$(attribute($name, text_at::<$place>, set_text::<$place>),)*]
    };
}

pub const DESCRIPTORS: &[Built] = descriptors![
    "family" = 0,
    "ascentOverride" = 1,
    "descentOverride" = 2,
    "display" = 3,
    "featureSettings" = 4,
    "lineGapOverride" = 5,
    "sizeAdjust" = 6,
    "stretch" = 7,
    "style" = 8,
    "unicodeRange" = 9,
    "variant" = 10,
    "variationSettings" = 11,
    "weight" = 12,
    "width" = 7,
];

pub const FACE: &[Built] = &[
    does(NEW, new_face),
    does("status", |call| {
        let status = call.mem.get(this_face(call)).status;
        Ok(word(call.interpreter, STATUS[usize::from(status)]))
    }),
    does("loaded", |call| Ok(call.mem.get(this_face(call)).loaded)),
    does("load", |call| {
        let r = this_face(call);
        load(call.interpreter, call.mem, r);
        Ok(call.mem.get(r).loaded)
    }),
];

/// §2.2 The load() method.
fn load(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Face>) {
    let of = mem.get(r);
    if of.source == Value::HOLE || of.status != Status::Unloaded as u16 {
        return;
    }
    mem.edit(r).status = Status::Loading as u16;
    if mem.get(r).is_in != 0 {
        let set = set_of(interpreter, mem);
        begins(interpreter, mem, set, r);
    }
    if !ask_next(interpreter, mem, r) {
        fails(interpreter, mem, r);
    }
}

/// Asks for the next part of its source that is an address, if there is one. A font of the machine by its name is none that a page has
/// here.
fn ask_next(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Face>) -> bool {
    let of = mem.get(r);
    let source = text::whole(interpreter.store, mem, of.source).to_string();
    let from = of.place as usize;
    for (i, part) in parts(&source).into_iter().enumerate().skip(from) {
        mem.edit(r).place = i as u32 + 1;
        let Part::Url(address) = part else { continue };
        let address = text::of_str(mem, &address);
        let document = window::document(interpreter, mem);
        let of = mem.get(r);
        let (base, sheet) = (of.base, of.sheet);
        let encoding = Encoding::of_number(of.encoding as u8);
        let base = match base {
            Value::HOLE => address::base_of(interpreter, mem, document),
            base => base,
        };
        let to = address::resolve_with(interpreter, mem, (base, encoding), address);
        if let Resolved::Is(address) = to {
            // css-fonts-4 §4.8.2: "potentially CORS-enabled" with the credentials of one's own origin.
            let how = How::of_element(Some("anonymous"));
            let asked = Request::new(interpreter, mem, address, how);
            let new = mem.edit(asked);
            new.set_purpose(Use::Font);
            (new.promise, new.by) = (face_value(r), sheet);
            request::ask(interpreter, mem, asked);
            return true;
        }
    }
    false
}

fn network_error(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Value {
    let why = "A network error occurred.";
    Value::object(exception::object(interpreter, mem, "NetworkError", why))
}

/// The faces that layout chooses among are others.
fn changes(interpreter: &Interpreter<'_>, mem: &mut Mem) {
    let document = window::document(interpreter, mem);
    Changes::note(mem, document);
}

/// A number of which no two fonts have the same.
fn number(bytes: &[u8]) -> [u32; 2] {
    let digest = EvpMd::Sha256.digest(bytes);
    let half = |at: usize| {
        let half = digest[at..].first_chunk().expect("32 bytes");
        u32::from_le_bytes(*half)
    };
    [half(0), half(4) | 1]
}

/// That of a body. The font of a site comes to each of its paths, and is one content of the store.
fn number_of(store: &Store, mem: &Mem, body: Value) -> [u32; 2] {
    let new = || number(&body::bytes(store, mem, body));
    let Some(name) = body.as_name() else {
        return new();
    };
    let known = web(store).fonts.lock();
    let mut known = known.unwrap_or_else(PoisonError::into_inner);
    *known.entry(Name(name)).or_insert_with(new)
}

/// What a rule says, for a face.
struct Said {
    /// What tells it from others: all of its text, with how many equal ones stand before it.
    key: Name,
    /// By the places of `NAMES`.
    texts: [Option<String>; 14],
    source: String,
    from: u32,
    base: Option<String>,
    encoding: Encoding,
}

fn said(store: &Store, rules: &Rules) -> Arc<Vec<Said>> {
    let derived = rules
        .derived
        .get_or_init(|| Arc::new(read_rules(store, rules)));
    let derived = derived.clone().downcast();
    derived.expect("nobody else derives something of them")
}

fn read_rules(store: &Store, rules: &Rules) -> Vec<Said> {
    let mut all: Vec<Said> = Vec::new();
    let mut seen: HashMap<String, u32, Seeded> = HashMap::default();
    for (sheet, nth) in &rules.faces {
        let used = rules.sheet(*sheet);
        let base = used.base.as_deref().map(|base| base.url.to_string());
        let encoding = used.base.as_deref().map(|base| base.encoding);
        let mut key = base.clone().unwrap_or_default();
        let mut texts = [const { None }; 14];
        let mut source = None;
        for (name, text) in &used.sheet.faces[*nth as usize].descriptors {
            let (name, text) = (store.text(*name).to_string(), text.to_string());
            key += &format!(";{name}:{text}");
            if name == "src" {
                source = Some(text);
            } else if let Some(at) = DESCRIPTORS_OF_RULES.iter().position(|of| *of == name) {
                texts[at] = Some(text);
            }
        }
        // §4.1: a rule without a family or a source is none.
        let (Some(source), Some(_)) = (source, &texts[0]) else {
            continue;
        };
        let before = seen.entry(key.clone()).or_default();
        key += &format!("#{before}");
        *before += 1;
        let from = used.from;
        all.push(Said {
            key: store.name(&key),
            texts,
            source,
            from,
            base: base.filter(|_| from != 0),
            encoding: encoding.unwrap_or(Encoding::UTF_8),
        });
    }
    all
}

/// Has the document's set begin with a face for each rule. Whether something changed by that.
pub fn follow(interpreter: &mut Interpreter<'_>, mem: &mut Mem, rules: &Rules) -> bool {
    let window = window::window(interpreter, mem);
    if rules.faces.is_empty() && mem.get(window).fonts.is_none() {
        return false;
    }
    let store: &Store = interpreter.store;
    let set = set_of(interpreter, mem);
    let said = said(store, rules);
    let all: Vec<Ref<Face>> = mem.get(set).faces.iter(mem).map(face_of).collect();
    let (old, scripts): (Vec<_>, Vec<_>) = all
        .into_iter()
        .partition(|r| mem.get(*r).rule != Value::HOLE);
    let key = |said: &Said| Value::name(said.key.0);
    let keys: Vec<Value> = said.iter().map(key).collect();
    if old
        .iter()
        .map(|r| mem.get(*r).rule)
        .eq(keys.iter().copied())
    {
        return false;
    }
    for r in &old {
        if !keys.contains(&mem.get(*r).rule) {
            take_out(interpreter, mem, set, *r);
        }
    }
    let mut faces = Vec::new();
    for (said, key) in said.iter().zip(keys) {
        let kept = old.iter().find(|r| mem.get(**r).rule == key).copied();
        let r = kept.unwrap_or_else(|| of_rule(interpreter, mem, said, key));
        faces.push(face_value(r));
    }
    faces.extend(scripts.into_iter().map(face_value));
    let list = std::mem::take(&mut mem.edit(set).faces).cut(mem, 0);
    let list = list.extend(mem, faces);
    mem.edit(set).faces = list;
    changes(interpreter, mem);
    true
}

fn of_rule(interpreter: &mut Interpreter<'_>, mem: &mut Mem, said: &Said, key: Value) -> Ref<Face> {
    let store: &Store = interpreter.store;
    let mut texts = List::default();
    for (i, (name, first)) in NAMES.iter().enumerate() {
        if *name == "width" {
            break;
        }
        let given = said.texts[i].as_deref();
        let text = match (i, given) {
            (0, Some(given)) => {
                let family = family(&Text::from(&*unquoted(given)));
                text::of_units(mem, &family)
            }
            (_, given) => {
                let own = given.and_then(|given| descriptor(store, name, given));
                text::of_str(mem, own.as_deref().unwrap_or(first))
            }
        };
        texts = texts.push(mem, text);
    }
    if let Some(width) = said.texts[13].as_deref()
        && let Some(width) = descriptor(store, "width", width)
    {
        let width = text::of_str(mem, &width);
        texts.set(mem, place("width") as u32, width);
    }
    let promise = interpreter.new_promise(mem);
    interpreter.be_quiet(mem, promise);
    let source = text::of_str(mem, &said.source);
    let base = said.base.as_deref().map(|base| text::of_str(mem, base));
    let sheet = request::by_number(interpreter, mem, said.from);
    let (r, face) = mem.make::<Face>(0);
    (face.texts, face.source, face.loaded) = (texts, source, promise);
    (face.bytes, face.rule, face.is_in) = (Value::HOLE, key, 1);
    (face.sheet, face.base) = (sheet, base.unwrap_or(Value::HOLE));
    face.encoding = said.encoding.number().into();
    let object = platform::make(interpreter, mem, Home::FontFace, face_value(r));
    mem.edit(r).object = Value::object(object);
    r
}

/// The name that a `font-family` of a rule has: a string, or identifiers with a space between two.
fn unquoted(given: &str) -> String {
    let given = given.trim();
    let quote = given.chars().next().filter(|c| matches!(c, '"' | '\''));
    let inner = match quote {
        Some(quote) => given[1..].split(quote).next().unwrap_or(""),
        None => given,
    };
    match quote {
        Some(_) => inner.replace('\\', ""),
        None => inner.split_whitespace().collect::<Vec<_>>().join(" "),
    }
}

/// How many faces of a document's set are there.
pub fn faces_there(mem: &Mem, document: Ref<Node>) -> u32 {
    let window = window::showing(mem, document).map(|window| mem.get(window));
    let Some(set) = window.and_then(|window| window.fonts.some()) else {
        return 0;
    };
    let faces = mem.get(set).faces.iter(mem).map(face_of);
    faces
        .filter(|r| mem.get(*r).status == Status::Loaded as u16)
        .count() as u32
}

/// The faces of the set as layout has them. One that is not there and will not be is none of them. The document of a picker's list has those of its field's
/// that are there, as Blink's PopupMenuCSSFontSelector gives them, and asks for none.
pub fn of_page(interpreter: &mut Interpreter<'_>, mem: &Mem) -> Arc<PageFaces> {
    let lender = picker::lender(interpreter, mem);
    let lent = lender.and_then(|document| window::showing(mem, document));
    let window = lent.unwrap_or_else(|| window::window(interpreter, mem));
    let Some(set) = mem.get(window).fonts.some() else {
        return Arc::default();
    };
    let store: &Store = interpreter.store;
    let mut all = PageFaces::default();
    let mut table = thread(interpreter).faces.take();
    for (i, r) in (0..).zip(mem.get(set).faces.iter(mem).map(face_of)) {
        let of = mem.get(r);
        let is_there = of.status == Status::Loaded as u16;
        if of.status == Status::Error as u16 || lent.is_some() && !is_there {
            continue;
        }
        let says = |name: &str| {
            let text = of.texts.get(mem, place(name) as u32);
            text::whole(store, mem, text.expect("a text for each")).to_string()
        };
        let [low, high] = of.number.map(u64::from);
        let file = is_there.then_some(high << 32 | low);
        if let Some(file) = file {
            let mut bytes = || body::bytes(store, mem, of.bytes);
            let table = table.as_mut();
            if !table.is_some_and(|table| table.own(file, &mut bytes)) {
                continue;
            }
        }
        let family = families(&says("family")).remove(0);
        let ranges = ranges(&says("unicodeRange")).unwrap_or_default();
        let is_all = ranges == [(0, 0x10FFFF)];
        let face = PageFace {
            number: i,
            file,
            weight: span(&says("weight"), &|part| match part {
                "normal" => Some(400.0),
                "bold" => Some(700.0),
                part => part.parse().ok(),
            }),
            stretch: span(&says("stretch"), &|part| {
                let number = part.strip_suffix('%')?;
                number.parse().ok()
            }),
            is_italic: !says("style").starts_with("normal"),
            ranges: (!is_all).then(|| ranges.into()),
        };
        match all.0.iter_mut().find(|(name, _)| *name == family) {
            Some((_, faces)) => faces.push(face),
            None => all.0.push((family, vec![face])),
        }
    }
    thread(interpreter).faces = table;
    Arc::new(all)
}

/// The least and the greatest value of a descriptor that has one or two, or for a word that is no number the usual one.
fn span(given: &str, number: &dyn Fn(&str) -> Option<f64>) -> [Float; 2] {
    const WIDTHS: [(&str, f64); 9] = [
        ("ultra-condensed", 50.0),
        ("extra-condensed", 62.5),
        ("condensed", 75.0),
        ("semi-condensed", 87.5),
        ("normal", 100.0),
        ("semi-expanded", 112.5),
        ("expanded", 125.0),
        ("extra-expanded", 150.0),
        ("ultra-expanded", 200.0),
    ];
    let word = |part: &str| {
        let width = WIDTHS.iter().find(|(name, _)| *name == part);
        width.map_or(100.0, |(_, width)| *width)
    };
    let all = given.split_whitespace();
    let all: Vec<f64> = all.map(|part| number(part).unwrap_or(word(part))).collect();
    let (first, last) = (all.first(), all.last());
    [first, last].map(|end| Float::of(end.copied().unwrap_or(100.0)))
}

/// A text of the page waits for the face at this place of the set.
pub fn wanted(interpreter: &mut Interpreter<'_>, mem: &mut Mem, place: u32) {
    let set = set_of(interpreter, mem);
    if let Some(face) = mem.get(set).faces.get(mem, place) {
        load(interpreter, mem, face_of(face));
    }
}

/// No part of its source is to be had.
fn fails(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Face>) {
    let error = network_error(interpreter, mem);
    changes(interpreter, mem);
    let of = mem.edit(r);
    of.status = Status::Error as u16;
    let (promise, is_in) = (of.loaded, of.is_in != 0);
    interpreter.reject(mem, promise, error);
    if is_in {
        let set = set_of(interpreter, mem);
        look_after(interpreter, mem, set);
        ends(interpreter, mem, set, r, false);
    }
}

/// The request of a face was answered.
pub fn answered(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Request>, is_good: bool) {
    let face = mem.get(r).promise;
    if is_good {
        let body = mem.get(body::of(mem.get(r).answer)).body;
        let number = number_of(interpreter.store, mem, body);
        let of = mem.edit(face_of(face));
        (of.bytes, of.number) = (body, number);
    }
    let ended = web(interpreter.store).font_ended;
    tasks::queue(interpreter, mem, ended, [face, Value::boolean(is_good)]);
}

/// The task of a face in `A` whose part of the source came, or did not where `B` is false.
pub fn ended(s: &mut Step<'_, '_>) -> Next {
    let r = face_of(s.at(A));
    if s.at(B) != Value::TRUE {
        if !ask_next(s.interpreter, s.mem, r) {
            fails(s.interpreter, s.mem, r);
        }
        return Next::Return(Value::UNDEFINED);
    }
    let of = s.mem.edit(r);
    of.status = Status::Loaded as u16;
    let (promise, object, is_in) = (of.loaded, of.object, of.is_in != 0);
    changes(s.interpreter, s.mem);
    if is_in {
        let set = set_of(s.interpreter, s.mem);
        ends(s.interpreter, s.mem, set, r, true);
        look_after(s.interpreter, s.mem, set);
    }
    s.run_last(Machine::Settle, [promise, object, Value::FALSE])
}

/// The document's set, made when it is first asked for.
fn set_of(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Ref<FaceSet> {
    let window = window::window(interpreter, mem);
    if let Some(known) = mem.get(window).fonts.some() {
        return known;
    }
    let ready = interpreter.new_promise(mem);
    let (r, set) = mem.make::<FaceSet>(0);
    set.ready = ready;
    let state = Value::handle::<{ tag::STATE }, _>(r);
    let object = platform::make(interpreter, mem, Home::FontFaceSet, state);
    mem.edit(r).object = Value::object(object);
    mem.edit(window).fonts = r;
    if is_loaded(interpreter, mem) {
        settles(interpreter, mem, r);
    }
    r
}

/// §3 "pending on the environment" is no set of a document that is loaded, and none of a worker.
fn is_loaded(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    worker::of_realm(mem, interpreter.realm).is_some() || tasks::is_loaded(interpreter, mem)
}

/// The document is loaded: see `is_loaded`.
pub fn document_loaded(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let window = window::window(interpreter, mem);
    if let Some(set) = mem.get(window).fonts.some() {
        settles(interpreter, mem, set);
    }
}

/// Has the task wait that finds the set loaded.
fn settles(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<FaceSet>) {
    let told = web(interpreter.store).fonts_loaded;
    let r = Value::handle::<{ tag::STATE }, _>(r);
    tasks::queue(interpreter, mem, told, [r]);
}

/// A face of the set begins to load: §3.1 "switch the FontFaceSet to loading" for the first.
fn begins(interpreter: &mut Interpreter<'_>, mem: &mut Mem, set: Ref<FaceSet>, r: Ref<Face>) {
    let loading = std::mem::take(&mut mem.edit(set).loading).push(mem, face_value(r));
    mem.edit(set).loading = loading;
    if mem.get(set).is_loading != 0 {
        return;
    }
    if mem.get(set).is_ready != 0 {
        let ready = interpreter.new_promise(mem);
        let of = mem.edit(set);
        (of.ready, of.is_ready) = (ready, 0);
    }
    mem.edit(set).is_loading = 1;
    let event = told_of(interpreter, mem, "loading", List::default());
    let object = mem.get(set).object;
    let given = [Value::object(event), object, Value::int(target::OUTSIDE)];
    tasks::queue(interpreter, mem, web(interpreter.store).dispatch, given);
}

fn without(mem: &mut Mem, list: List<Value>, v: Value) -> List<Value> {
    let rest: Vec<Value> = list.iter(mem).filter(|of| *of != v).collect();
    let list = list.cut(mem, 0);
    list.extend(mem, rest)
}

/// A face of the set is loaded, or was not to be had.
fn ends(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    set: Ref<FaceSet>,
    r: Ref<Face>,
    is_good: bool,
) {
    let loading = std::mem::take(&mut mem.edit(set).loading);
    let loading = without(mem, loading, face_value(r));
    let is_last = loading.is_empty();
    mem.edit(set).loading = loading;
    if is_good {
        let loaded = std::mem::take(&mut mem.edit(set).loaded).push(mem, face_value(r));
        mem.edit(set).loaded = loaded;
    } else {
        let failed = std::mem::take(&mut mem.edit(set).failed).push(mem, face_value(r));
        mem.edit(set).failed = failed;
    }
    if is_last {
        settles(interpreter, mem, set);
    }
}

/// An event of the interface FontFaceSetLoadEvent with these faces.
fn told_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    kind: &str,
    faces: List<Value>,
) -> Ref<Object> {
    let objects: Vec<Value> = faces
        .iter(mem)
        .map(|v| mem.get(face_of(v)).object)
        .collect();
    let objects = List::default().extend(mem, objects);
    let objects = Row::value(Row::of(mem, objects));
    let home = Home::FontFaceSetLoadEvent;
    event::create(interpreter, mem, home, kind, 0, &[("fontfaces", objects)])
}

/// §3.1 "switch the FontFaceSet to loaded" for the set in `A`, if nothing keeps it.
pub fn loaded(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const DONE: i32 = 1;
    const TOLD: i32 = 2;
    const FAILED: i32 = 3;
    let set = s.at(A).as_handle::<{ tag::STATE }, FaceSet>();
    let set = set.expect("the set");
    match s.stage() {
        0 => {
            if !s.mem.get(set).loading.is_empty() || !is_loaded(s.interpreter, s.mem) {
                return Next::Return(Value::UNDEFINED);
            }
            let of = s.mem.get(set);
            if of.is_ready != 0 {
                return s.to(DONE);
            }
            let given = [of.ready, of.object, Value::FALSE];
            s.mem.edit(set).is_ready = 1;
            s.run(Machine::Settle, given, GOT, DONE)
        }
        DONE => {
            if s.mem.get(set).is_loading == 0 {
                return Next::Return(Value::UNDEFINED);
            }
            let of = s.mem.edit(set);
            of.is_loading = 0;
            let (faces, object) = (std::mem::take(&mut of.loaded), of.object);
            let event = told_of(s.interpreter, s.mem, "loadingdone", faces);
            let given = [Value::object(event), object, Value::int(target::OUTSIDE)];
            s.run(web(s.interpreter.store).dispatch, given, GOT, TOLD)
        }
        TOLD => {
            let of = s.mem.edit(set);
            let (faces, object) = (std::mem::take(&mut of.failed), of.object);
            if faces.is_empty() {
                return Next::Return(Value::UNDEFINED);
            }
            let event = told_of(s.interpreter, s.mem, "loadingerror", faces);
            let given = [Value::object(event), object, Value::int(target::OUTSIDE)];
            s.run(web(s.interpreter.store).dispatch, given, GOT, FAILED)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

fn this_set(call: &Call<'_, '_>) -> Ref<FaceSet> {
    let state = platform::state(call.mem, call.this_node());
    let set = state.as_handle::<{ tag::STATE }, FaceSet>();
    set.expect("a set has its state")
}

/// The set's entries for `iterable`.
pub fn pair_at(mem: &Mem, r: Ref<Object>, i: u32) -> Option<[Value; 2]> {
    let set = platform::state(mem, r).as_handle::<{ tag::STATE }, FaceSet>();
    let face = mem
        .get(set.expect("a set has its state"))
        .faces
        .get(mem, i)?;
    Some([mem.get(face_of(face)).object; 2])
}

/// The face that the first argument is.
fn given_face(call: &Call<'_, '_>) -> Ref<Face> {
    face_of(platform::state(call.mem, call.given_node(0)))
}

/// Takes a face out of the set.
fn take_out(interpreter: &Interpreter<'_>, mem: &mut Mem, set: Ref<FaceSet>, r: Ref<Face>) {
    let v = face_value(r);
    let was_loading = mem.get(set).loading.iter(mem).any(|of| of == v);
    let of = mem.edit(set);
    let lists = [
        &mut of.faces,
        &mut of.loading,
        &mut of.loaded,
        &mut of.failed,
    ]
    .map(std::mem::take);
    let [faces, loading, loaded, failed] = lists.map(|list| without(mem, list, v));
    let is_last = was_loading && loading.is_empty();
    let of = mem.edit(set);
    (of.faces, of.loading, of.loaded, of.failed) = (faces, loading, loaded, failed);
    mem.edit(r).is_in = 0;
    changes(interpreter, mem);
    if is_last {
        settles(interpreter, mem, set);
    }
}

/// §4 The FontFaceSource interface, of a document and of a worker's global object.
pub const SOURCE: &[Built] = &[does("fonts", |call| {
    let styled = sheets::styled(call.interpreter, call.mem);
    follow(call.interpreter, call.mem, styled.rules());
    let set = set_of(call.interpreter, call.mem);
    Ok(call.mem.get(set).object)
})];

pub const SET: &[Built] = &[
    does("size", |call| {
        let count = call.mem.get(this_set(call)).faces.len();
        Ok(Value::number(count.into()))
    }),
    does("has", |call| {
        Ok(Value::boolean(call.mem.get(given_face(call)).is_in != 0))
    }),
    does("add", |call| {
        let (set, r) = (this_set(call), given_face(call));
        if call.mem.get(r).is_in == 0 {
            call.mem.edit(r).is_in = 1;
            let faces = std::mem::take(&mut call.mem.edit(set).faces).push(call.mem, face_value(r));
            call.mem.edit(set).faces = faces;
            changes(call.interpreter, call.mem);
            if call.mem.get(r).status == Status::Loading as u16 {
                begins(call.interpreter, call.mem, set, r);
            }
        }
        Ok(call.this)
    }),
    does("delete", |call| {
        let (set, r) = (this_set(call), given_face(call));
        let was_in = call.mem.get(r).is_in != 0;
        if was_in {
            take_out(call.interpreter, call.mem, set, r);
        }
        Ok(Value::boolean(was_in))
    }),
    does("clear", |call| {
        let set = this_set(call);
        let faces: Vec<Value> = call.mem.get(set).faces.iter(call.mem).collect();
        for face in faces {
            take_out(call.interpreter, call.mem, set, face_of(face));
        }
        Ok(Value::UNDEFINED)
    }),
    does("status", |call| {
        let is_loading = call.mem.get(this_set(call)).is_loading != 0;
        Ok(word(
            call.interpreter,
            if is_loading { "loading" } else { "loaded" },
        ))
    }),
    does("ready", |call| Ok(call.mem.get(this_set(call)).ready)),
    does("check", |call| {
        let set = this_set(call);
        let faces = match matching(call, set) {
            Ok(faces) => faces,
            Err(why) => return Err(exception::throw(call, "SyntaxError", &why)),
        };
        let is_loaded = |r: &Ref<Face>| call.mem.get(*r).status == Status::Loaded as u16;
        Ok(Value::boolean(faces.iter().all(is_loaded)))
    }),
    does("load", |call| {
        let set = this_set(call);
        let promise = call.interpreter.new_promise(call.mem);
        let faces = match matching(call, set) {
            Ok(faces) => faces,
            Err(why) => {
                let error = exception::object(call.interpreter, call.mem, "SyntaxError", &why);
                let error = Value::object(error);
                call.interpreter.reject(call.mem, promise, error);
                return Ok(promise);
            }
        };
        for face in &faces {
            load(call.interpreter, call.mem, *face);
        }
        let row = [promise]
            .into_iter()
            .chain(faces.into_iter().map(face_value));
        let row = List::default().extend(call.mem, row);
        let row = Row::value(Row::of(call.mem, row));
        let waits = std::mem::take(&mut call.mem.edit(set).waits).push(call.mem, row);
        call.mem.edit(set).waits = waits;
        look_after(call.interpreter, call.mem, set);
        Ok(promise)
    }),
];

/// §3.2, its last step: settles the promises of load() whose faces are all there, or of which one is not to be had.
fn look_after(interpreter: &mut Interpreter<'_>, mem: &mut Mem, set: Ref<FaceSet>) {
    let waits: Vec<Value> = mem.get(set).waits.iter(mem).collect();
    let mut left = Vec::new();
    for wait in waits {
        let cells: Vec<Value> = mem.get(Row::at(wait)).cells.iter(mem).collect();
        let (promise, faces) = cells.split_first().expect("a promise first");
        let of = |v: &Value| mem.get(face_of(*v));
        if faces.iter().any(|v| of(v).status == Status::Error as u16) {
            let error = network_error(interpreter, mem);
            let given = [*promise, error, Value::TRUE];
            tasks::queue(interpreter, mem, Machine::Settle, given);
            continue;
        }
        if !faces.iter().all(|v| of(v).status == Status::Loaded as u16) {
            left.push(wait);
            continue;
        }
        let objects: Vec<Value> = faces.iter().map(|v| of(v).object).collect();
        let objects = List::default().extend(mem, objects);
        let objects = interpreter.array(mem, objects);
        tasks::queue(
            interpreter,
            mem,
            Machine::Settle,
            [*promise, objects, Value::FALSE],
        );
    }
    let waits = std::mem::take(&mut mem.edit(set).waits).cut(mem, 0);
    let waits = waits.extend(mem, left);
    mem.edit(set).waits = waits;
}

/// The families of a `font-family`, without their quotes.
fn families(given: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut quote = None;
    let mut characters = given.chars();
    while let Some(c) = characters.next() {
        let last = all.last_mut().expect("one at least");
        match c {
            '\\' => last.extend(characters.next()),
            '"' | '\'' if quote.is_none() => quote = Some(c),
            c if quote == Some(c) => quote = None,
            ',' if quote.is_none() => all.push(String::new()),
            c => last.push(c),
        }
    }
    all.iter().map(|name| name.trim().to_lowercase()).collect()
}

/// How far a face's weight is from the one that is asked for: css-fonts-4 §5.2, the least first.
fn distance(face: &str, asked: f64) -> (u8, f64) {
    let number = |part: &str| match part {
        "normal" => 400.0,
        "bold" => 700.0,
        part => part.parse().unwrap_or(400.0),
    };
    let ends: Vec<f64> = face.split_whitespace().map(number).collect();
    let (low, high) = (ends[0], ends[ends.len() - 1]);
    if low <= asked && asked <= high {
        return (0, 0.0);
    }
    let is_above = low > asked;
    let gap = if is_above { low - asked } else { asked - high };
    match is_above {
        true if (400.0..=500.0).contains(&asked) && low <= 500.0 => (1, gap),
        true if asked > 500.0 => (1, gap),
        true => (3, gap),
        false => (2, gap),
    }
}

/// §3.1 "find the matching font faces" for the arguments of load() and check().
fn matching(call: &mut Call<'_, '_>, set: Ref<FaceSet>) -> Result<Vec<Ref<Face>>, String> {
    let store: &Store = call.interpreter.store;
    let given = text::whole(store, call.mem, call.given(0)).to_string();
    let refusal = || format!("Could not resolve '{given}' as a font.");
    let shown = text::whole(store, call.mem, call.given(1)).to_string();
    property(store, "font", &given).ok_or_else(refusal)?;
    let block = renderer_css::block::read(store, &Text::from(&*format!("font:{given}")), false);
    let of = |name: &str| {
        let units: Vec<u16> = name.encode_utf16().collect();
        let of = Of::named(store, &units).expect("a property");
        String::from_utf16_lossy(&block.text(store, of))
    };
    let (style, weight) = (of("font-style"), of("font-weight"));
    let weight = match weight.as_str() {
        "bold" | "bolder" => 700.0,
        "lighter" => 100.0,
        weight => weight.parse().unwrap_or(400.0),
    };
    let faces: Vec<Ref<Face>> = call
        .mem
        .get(set)
        .faces
        .iter(call.mem)
        .map(face_of)
        .collect();
    let says = |r: Ref<Face>, name: &str| {
        let text = call.mem.get(r).texts.get(call.mem, place(name) as u32);
        text::whole(store, call.mem, text.expect("a text for each")).to_string()
    };
    let mut found = Vec::new();
    for family in families(&of("font-family")) {
        let of_family = faces
            .iter()
            .filter(|r| families(&says(**r, "family"))[0] == family);
        let rank = |r: &Ref<Face>| {
            let is_slanted = |style: &str| style != "normal";
            let differs = is_slanted(&says(*r, "style")) != is_slanted(&style);
            (differs, distance(&says(*r, "weight"), weight))
        };
        let ranked: Vec<_> = of_family.map(|r| (rank(r), *r)).collect();
        let least = ranked
            .iter()
            .map(|of| of.0)
            .reduce(|a, b| if b < a { b } else { a });
        let best = ranked.into_iter().filter(|of| Some(of.0) == least);
        found.extend(best.map(|of| of.1));
    }
    found.retain(|r| {
        let ranges = ranges(&says(*r, "unicodeRange")).expect("it was read before");
        let is_in = |c: char| ranges.iter().any(|(a, b)| (*a..=*b).contains(&c.into()));
        shown.chars().any(is_in)
    });
    Ok(found)
}
