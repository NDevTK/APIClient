//! HTML §6.11.3 The DataTransfer interface, with its DataTransferItemList and DataTransferItem.
//!
//! Residual. Not covered: `webkitGetAsEntry()` and `getAsFileSystemHandle()` of a file that was dropped. The next diff builds: the entries of a
//! directory that is dropped, which the host reads for the drop alone. Absence shows as: a page that takes directories has none.

use crate::blob;
use crate::exception;
use crate::given::{Given, GivenText};
use crate::member::{Built, NEW, attribute, does, web};
use crate::platform;
use crate::tasks;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::store::{Name, Store};
use renderer_js::text;
use url::Url;

const PNG: &str = "image/png";

/// Blink's DataTransferAccessPolicy, §6.11.2 "drag data store mode", and what a script made itself, which has no effects to say.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Own,
    /// That of a copy.
    Writes,
    /// That of a paste.
    Reads,
    /// The event is over.
    Over,
    /// "Protected mode": of a drag that goes on. The types are told, and nothing of what they are of.
    Types,
}

/// Which effects a drag may have, as bits: Blink's DragOperationsMask.
pub mod effect {
    pub const NONE: u32 = 0;
    pub const COPY: u32 = 1;
    pub const LINK: u32 = 2;
    pub const MOVE: u32 = 4;
    pub const EVERY: u32 = COPY | LINK | MOVE;
}

/// The words of `effectAllowed` by those bits, and behind them the one of a source that said nothing.
const ALLOWED: [&str; 9] = [
    "none",
    "copy",
    "link",
    "copyLink",
    "move",
    "copyMove",
    "linkMove",
    "all",
    "uninitialized",
];
const UNSAID: u16 = 8;
/// Of `Transfer::allowed`: it is of no drag, and what a script sets of the two is ignored, as in Chrome 159.
const NO_DRAG: u16 = 9;

/// What a clipboard has: the text, the markup and the bytes of the picture, and a `Row` of each type of a site's own with its data. Null for
/// each that there is none of.
#[derive(Clone, Copy)]
pub struct Forms {
    pub text: Value,
    pub html: Value,
    pub picture: Value,
    pub custom: Value,
}

impl Forms {
    pub const NONE: Forms = Forms {
        text: Value::NULL,
        html: Value::NULL,
        picture: Value::NULL,
        custom: Value::NULL,
    };
}

record! {
    /// §6.11.2 "drag data store".
    pub struct Transfer = 136 {
        /// The number of a `Mode`.
        mode: u16,
        /// A place of `ALLOWED`, or `NO_DRAG`, and one of its first bits for `dropEffect`.
        allowed: u16,
        effect: u16,
        gap: u32,
        /// 1 where a drag that goes on has files, of which nothing else is known yet.
        has_files: u32,
        /// The "drag data store item list": of each a `Row` of its type and its data, a text or a File, and whether that is the clipboard's.
        entries: List<Value>,
        /// Its FileList.
        files: Value,
        /// The frozen array of the types, or a hole until it is asked for.
        types: Value,
    }
}

fn of(mem: &Mem, r: Ref<Object>) -> Ref<Transfer> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("a DataTransfer or its list has the store")
}

fn this(call: &Call<'_, '_>) -> Ref<Transfer> {
    of(call.mem, call.this_node())
}

/// The type and the data.
fn parts(mem: &Mem, entry: Value) -> [Value; 2] {
    let cells = *mem.get(Row::at(entry)).cells;
    [0, 1].map(|i| cells.get(mem, i).expect("an entry has two parts"))
}

fn is_file(mem: &Mem, entry: Value) -> bool {
    parts(mem, entry)[1].as_object().is_some()
}

fn entries(mem: &Mem, r: Ref<Transfer>) -> Vec<Value> {
    mem.get(r).entries.iter(mem).collect()
}

fn files(mem: &Mem, r: Ref<Transfer>) -> Cells<Value> {
    let state = platform::state(mem, mem.get(r).files.as_object().expect("made with it"));
    *mem.get(Row::at(state)).cells
}

/// Gives the store other entries. Its FileList stays the same object, and its types are listed anew when they are asked for.
fn becomes(mem: &mut Mem, r: Ref<Transfer>, entries: &[Value]) {
    let files = entries.iter().map(|entry| parts(mem, *entry)[1]);
    let files: Vec<Value> = files.filter(|data| data.as_object().is_some()).collect();
    let files = List::default().extend(mem, files);
    let entries = List::default().extend(mem, entries.iter().copied());
    let new = mem.edit(r);
    (new.entries, new.types) = (entries, Value::HOLE);
    let list = new.files.as_object().expect("made with it");
    let row = Row::at(platform::state(mem, list));
    mem.edit(row).cells = files;
}

/// Adds an entry behind the others, and gives its object.
fn push(call: &mut Call<'_, '_>, r: Ref<Transfer>, kind: Value, data: Value) -> Value {
    let row = List::default().extend(call.mem, [kind, data]);
    let entry = Row::value(Row::of(call.mem, row));
    let mut all = entries(call.mem, r);
    all.push(entry);
    becomes(call.mem, r, &all);
    item(call.interpreter, call.mem, entry)
}

fn item(interpreter: &mut Interpreter<'_>, mem: &mut Mem, entry: Value) -> Value {
    Value::object(platform::make(
        interpreter,
        mem,
        Home::DataTransferItem,
        entry,
    ))
}

fn make(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Ref<Object> {
    let files = blob::list(interpreter, mem, &[]);
    let (r, new) = mem.make::<Transfer>(0);
    (new.files, new.types) = (files, Value::HOLE);
    let state = Value::handle::<{ tag::STATE }, _>(r);
    platform::make(interpreter, mem, Home::DataTransfer, state)
}

/// The one of an act of the person's, with these.
pub fn with(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    mode: Mode,
    forms: Forms,
) -> Ref<Object> {
    let object = make(interpreter, mem);
    let r = of(mem, object);
    let new = mem.edit(r);
    (new.mode, new.allowed) = (mode as u16, NO_DRAG);
    let store = interpreter.store;
    let empty = Value::name(Name::EMPTY.0);
    let name = |of: &str| Value::name(store.name(of).0);
    let Forms { text, html, .. } = forms;
    let mut given = vec![
        (name("text/plain"), text),
        (name("text/html"), html),
        (name(PNG), forms.picture),
    ];
    given.retain(|of| of.1 != Value::NULL);
    if forms.custom != Value::NULL {
        let cells = *mem.get(Row::at(forms.custom)).cells;
        let pairs: Vec<_> = cells.iter(mem).collect();
        // Chrome looks for these two in the forms that the system has for them, where there is nothing of a site's own.
        given.extend(pairs.as_chunks().0.iter().map(|[kind, data]| {
            let is_other = [name(PNG), name("text/rtf")].contains(kind);
            (*kind, if is_other { empty } else { *data })
        }));
    }
    let mut all = Vec::new();
    for (kind, data) in given {
        let data = match kind == name(PNG) {
            true => picture(interpreter, mem, data),
            false => data,
        };
        let row = List::default().extend(mem, [kind, data, Value::TRUE]);
        all.push(Row::value(Row::of(mem, row)));
    }
    if !all.is_empty() {
        becomes(mem, r, &all);
    }
    object
}

/// That of a drag, with a text of each of these types. `allowed`: what the source allows, or none for that of the source itself, which has not said.
pub fn of_drag(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    mode: Mode,
    texts: &[[Value; 2]],
    allowed: Option<u32>,
) -> Ref<Object> {
    let object = make(interpreter, mem);
    let r = of(mem, object);
    let new = mem.edit(r);
    new.mode = mode as u16;
    new.allowed = allowed.map_or(UNSAID, |of| of as u16);
    new.effect = allowed.map_or(effect::NONE, by_itself) as u16;
    let mut all = Vec::new();
    for pair in texts {
        let row = List::default().extend(mem, *pair);
        all.push(Row::value(Row::of(mem, row)));
    }
    becomes(mem, r, &all);
    object
}

/// A drag that goes on has files too.
pub fn has_files(mem: &mut Mem, object: Ref<Object>) {
    let r = of(mem, object);
    mem.edit(r).has_files = 1;
}

/// What a drag does over an element that takes it and says no effect: Blink's DefaultOperationForDrag.
fn by_itself(allowed: u32) -> u32 {
    let first = [effect::MOVE, effect::COPY, effect::LINK].into_iter();
    match allowed {
        effect::EVERY => effect::COPY,
        _ => first
            .into_iter()
            .find(|of| allowed & of != 0)
            .unwrap_or(effect::NONE),
    }
}

/// §6.11.5: the effect of the drag where an event of it was canceled, which is none where the source does not allow that.
pub fn effect_of(mem: &Mem, object: Ref<Object>) -> u32 {
    let of = mem.get(of(mem, object));
    u32::from(of.effect) & allowed_of(mem, object)
}

/// What the source allows.
pub fn allowed_of(mem: &Mem, object: Ref<Object>) -> u32 {
    match mem.get(of(mem, object)).allowed {
        UNSAID => effect::EVERY,
        allowed => allowed.into(),
    }
}

/// The store of the source is in another mode from now on, and says this effect.
pub fn turns(mem: &mut Mem, object: Ref<Object>, mode: Mode, effect: u32) {
    let r = of(mem, object);
    let new = mem.edit(r);
    (new.mode, new.effect) = (mode as u16, effect as u16);
}

/// Each type of a text that it has, with the text, and whether it has a file.
pub fn texts(mem: &Mem, object: Ref<Object>) -> (Vec<[Value; 2]>, bool) {
    let all = entries(mem, of(mem, object));
    let texts = all.iter().filter(|entry| !is_file(mem, **entry));
    let texts: Vec<_> = texts.map(|entry| parts(mem, *entry)).collect();
    let has_file = texts.len() < all.len();
    (texts, has_file)
}

/// The File that a picture of the clipboard is, as Blink's DataObjectItem::GetAsFile makes it.
fn picture(interpreter: &mut Interpreter<'_>, mem: &mut Mem, bytes: Value) -> Value {
    let [kind, name] = [PNG, "image.png"].map(|of| Value::name(interpreter.store.name(of).0));
    let now = interpreter.now(mem).floor();
    Value::object(blob::make(interpreter, mem, [bytes, kind, name], now))
}

/// The event of the act is over: "the drag data store is in the protected mode" has nothing of it told any more, nor do the items that a
/// script kept.
pub fn closes(mem: &mut Mem, object: Ref<Object>) {
    let r = of(mem, object);
    for entry in entries(mem, r) {
        let cells = List::default().extend(mem, [Value::name(Name::EMPTY.0), Value::HOLE]);
        mem.edit(Row::at(entry)).cells = cells;
    }
    becomes(mem, r, &[]);
    mem.edit(r).mode = Mode::Over as u16;
}

/// The types of a site's own that it has, each with its data, in the order that Chrome writes them in.
pub fn custom(store: &Store, mem: &Mem, object: Ref<Object>) -> Vec<[Vec<u16>; 2]> {
    let all = entries(mem, of(mem, object)).into_iter();
    let all = all.filter(|entry| {
        let own = ["text/plain", "text/html", "downloadurl"];
        !is_file(mem, *entry) && !own.iter().any(|of| is_text_of(store, mem, *entry, of))
    });
    let all = all.map(|entry| parts(mem, entry).map(|of| text::units(store, mem, of)));
    let mut all: Vec<_> = all.collect();
    all.sort();
    all
}

/// The text of a type that it has.
pub fn text_of(store: &Store, mem: &Mem, object: Ref<Object>, kind: &str) -> Option<String> {
    let mut all = entries(mem, of(mem, object)).into_iter();
    let entry = all.find(|entry| is_text_of(store, mem, *entry, kind))?;
    Some(text::whole(store, mem, parts(mem, entry)[1]).to_string())
}

/// The type that a format stands for, and whether it asks for the first address of a list of them.
fn format(call: &Call<'_, '_>) -> (String, bool) {
    let said = call.text_of(0).expect("it was converted").to_string();
    let said = said.trim_matches([' ', '\t', '\n', '\x0C', '\r']);
    let said = said.to_ascii_lowercase();
    if said == "text" || said.starts_with("text/plain;") {
        return ("text/plain".to_owned(), false);
    }
    if said == "url" || said.starts_with("text/uri-list;") {
        return ("text/uri-list".to_owned(), true);
    }
    (said, false)
}

fn is_text_of(store: &Store, mem: &Mem, entry: Value, kind: &str) -> bool {
    !is_file(mem, entry) && text::whole(store, mem, parts(mem, entry)[0]).to_string() == kind
}

/// The first address of a `text/uri-list`: RFC 2483 §5 The text/uri-list Internet Media Type.
fn address(all: &str) -> &str {
    let mut lines = all.split('\n').map(str::trim);
    let is_one = |line: &&str| !line.starts_with('#') && Url::parse(line, None).is_some();
    lines.find(is_one).unwrap_or("")
}

/// Whether it says what its entries are.
fn is_read(call: &Call<'_, '_>) -> bool {
    call.mem.get(this(call)).mode != Mode::Types as u16
}

/// Sets one of the two words of a drag, where its mode is one of these. Another word is ignored.
fn says(
    call: &mut Call<'_, '_>,
    of: &[&str],
    modes: &[Mode],
    set: impl FnOnce(&mut Transfer, u16),
) -> Result<Value, Stop> {
    let word = call.text_of(0).expect("it was converted").to_string();
    let r = this(call);
    let now = call.mem.get(r);
    let is_open = now.allowed != NO_DRAG && modes.iter().any(|mode| *mode as u16 == now.mode);
    let is_open = is_open && now.mode != Mode::Own as u16;
    if let Some(at) = of.iter().position(|own| *own == word).filter(|_| is_open) {
        set(call.mem.edit(r), at as u16);
    }
    Ok(Value::UNDEFINED)
}

fn stays(_: &mut Call<'_, '_>) -> Result<Value, Stop> {
    Ok(Value::UNDEFINED)
}

pub const TRANSFER: &[Built] = &[
    does(NEW, |call| {
        let r = make(call.interpreter, call.mem);
        platform::made(call, r)
    }),
    attribute(
        "dropEffect",
        |call| {
            let word = ALLOWED[usize::from(call.mem.get(this(call)).effect)];
            Ok(Value::name(call.store().name(word).0))
        },
        |call| {
            let single = ["none", "copy", "link", "", "move"];
            let modes = [Mode::Types, Mode::Reads, Mode::Writes];
            says(call, &single, &modes, |of, at| of.effect = at)
        },
    ),
    attribute(
        "effectAllowed",
        |call| {
            let of = call.mem.get(this(call));
            let word = match (of.mode == Mode::Own as u16, of.allowed) {
                (true, _) => "none",
                (_, NO_DRAG) => ALLOWED[usize::from(UNSAID)],
                (_, allowed) => ALLOWED[usize::from(allowed)],
            };
            Ok(Value::name(call.store().name(word).0))
        },
        |call| says(call, &ALLOWED, &[Mode::Writes], |of, at| of.allowed = at),
    ),
    // Each time another object, as in Chrome 159, where the standard has it be the same.
    does("items", |call| {
        let state = platform::state(call.mem, call.this_node());
        let list = Home::DataTransferItemList;
        let list = platform::make(call.interpreter, call.mem, list, state);
        Ok(Value::object(list))
    }),
    does("setDragImage", stays),
    does("types", |call| {
        let r = this(call);
        if call.mem.get(r).types == Value::HOLE {
            let all = entries(call.mem, r).into_iter();
            let texts = all.filter(|entry| !is_file(call.mem, *entry));
            let mut types: Vec<Value> = texts.map(|entry| parts(call.mem, entry)[0]).collect();
            let has_files = call.mem.get(r).has_files != 0;
            if has_files || !files(call.mem, r).is_empty() {
                types.push(Value::name(call.store().name("Files").0));
            }
            let types = List::default().extend(call.mem, types);
            let array = call.interpreter.array(call.mem, types);
            let object = array.as_object().expect("an array");
            call.interpreter.restrict(call.mem, object, true);
            call.mem.edit(r).types = array;
        }
        Ok(call.mem.get(r).types)
    }),
    does("getData", |call| {
        let (store, (kind, is_first)) = (call.store(), format(call));
        let mut all = entries(call.mem, this(call)).into_iter();
        let found = all.find(|entry| is_text_of(store, call.mem, *entry, &kind));
        let data = found.map(|entry| parts(call.mem, entry)[1]);
        match data.filter(|_| is_read(call)) {
            Some(data) if is_first => {
                let all = text::whole(store, call.mem, data).to_string();
                Ok(Value::name(store.name(address(&all)).0))
            }
            data => Ok(data.unwrap_or(Value::name(store.name("").0))),
        }
    }),
    does("setData", |call| {
        if !is_written(call) {
            return Ok(Value::UNDEFINED);
        }
        let (kind, _) = format(call);
        removes(call, Some(&kind));
        let (r, data) = (this(call), call.given(1));
        let kind = Value::name(call.store().name(&kind).0);
        push(call, r, kind, data);
        Ok(Value::UNDEFINED)
    }),
    does("clearData", |call| {
        if !is_written(call) {
            return Ok(Value::UNDEFINED);
        }
        let kind = (call.given(0) != Value::HOLE).then(|| format(call).0);
        removes(call, kind.as_deref());
        Ok(Value::UNDEFINED)
    }),
    does("files", |call| Ok(call.mem.get(this(call)).files)),
];

/// CanWriteData
fn is_written(call: &Call<'_, '_>) -> bool {
    let mode = call.mem.get(this(call)).mode;
    [Mode::Own, Mode::Writes]
        .iter()
        .any(|of| *of as u16 == mode)
}

/// Takes the text of the type out of the store, or every text.
fn removes(call: &mut Call<'_, '_>, kind: Option<&str>) {
    let (r, store) = (this(call), call.store());
    let mut all = entries(call.mem, r);
    all.retain(|entry| match kind {
        Some(kind) => !is_text_of(store, call.mem, *entry, kind),
        None => is_file(call.mem, *entry),
    });
    becomes(call.mem, r, &all);
}

pub fn count(mem: &Mem, list: Ref<Object>) -> u32 {
    mem.get(of(mem, list)).entries.len()
}

/// The item at the index of a DataTransferItemList: each time it is asked for another object, as in Chrome 159.
pub fn at(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    list: Ref<Object>,
    index: u32,
) -> Option<Value> {
    let entry = mem.get(of(mem, list)).entries.get(mem, index)?;
    Some(item(interpreter, mem, entry))
}

pub const LIST: &[Built] = &[
    does("length", |call| {
        Ok(Value::number(count(call.mem, call.this_node()).into()))
    }),
    does("add", |call| {
        if !is_written(call) {
            return Ok(Value::NULL);
        }
        let (r, data) = (this(call), call.given(0));
        if data.as_object().is_some() {
            let file = blob::of(call.store(), call.mem, data);
            let kind = call.mem.get(file.expect("it was converted")).kind;
            return Ok(push(call, r, kind, data));
        }
        let (store, kind) = (call.store(), call.given(1));
        let said = text::whole(store, call.mem, kind).to_string();
        let mut all = entries(call.mem, r).into_iter();
        if all.any(|entry| is_text_of(store, call.mem, entry, &said)) {
            let why = format!("An item already exists for type '{said}'.");
            return Err(exception::throw(call, "NotSupportedError", &why));
        }
        Ok(push(call, r, kind, data))
    }),
    does("remove", |call| {
        if !is_written(call) {
            return Err(exception::throw(
                call,
                "InvalidStateError",
                "The list is not writable.",
            ));
        }
        let (r, index) = (this(call), call.number(0) as usize);
        let mut all = entries(call.mem, r);
        if index < all.len() {
            all.remove(index);
            becomes(call.mem, r, &all);
        }
        Ok(Value::UNDEFINED)
    }),
    does("clear", |call| {
        if !is_written(call) {
            return Ok(Value::UNDEFINED);
        }
        let r = this(call);
        becomes(call.mem, r, &[]);
        Ok(Value::UNDEFINED)
    }),
];

fn entry(call: &Call<'_, '_>) -> Value {
    platform::state(call.mem, call.this_node())
}

pub const ITEM: &[Built] = &[
    does("kind", |call| {
        let word = match parts(call.mem, entry(call))[1] {
            Value::HOLE => "",
            data if data.as_object().is_some() => "file",
            _ => "string",
        };
        Ok(Value::name(call.store().name(word).0))
    }),
    does("type", |call| Ok(parts(call.mem, entry(call))[0])),
    does("getAsString", |call| {
        let (callback, entry) = (call.given(0), entry(call));
        let data = parts(call.mem, entry)[1];
        if callback != Value::NULL && data != Value::HOLE && !is_file(call.mem, entry) {
            let given = List::default().extend(call.mem, [data]);
            let given = Row::value(Row::of(call.mem, given));
            let machine = web(call.store()).calls_back;
            tasks::queue(call.interpreter, call.mem, machine, [callback, given]);
        }
        Ok(Value::UNDEFINED)
    }),
    does("getAsFile", |call| {
        let entry = entry(call);
        let Some(file) = parts(call.mem, entry)[1].as_object() else {
            return Ok(Value::NULL);
        };
        let cells = *call.mem.get(Row::at(entry)).cells;
        // One of the clipboard is made anew each time that it is asked for, as in Chrome 159.
        Ok(Value::object(match cells.get(call.mem, 2) {
            Some(_) => blob::copy(call.interpreter, call.mem, file),
            None => file,
        }))
    }),
    // Of what a script put there Chrome 159 says none.
    does("webkitGetAsEntry", |_| Ok(Value::NULL)),
];
