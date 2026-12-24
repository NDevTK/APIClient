//! XHR §4 Interface FormData, HTML §4.10.22.4 Constructing the entry list and §4.10.22.7 Multipart form data.

use crate::blob::{self, Blob};
use crate::body;
use crate::control;
use crate::event;
use crate::exception;
use crate::given::{Given, GivenText};
use crate::member::{Built, NEW, does, steps, web};
use crate::platform;
use crate::state::States;
use crate::url_record::text_of;
use renderer_dom::control::flag;
use renderer_dom::node::{self, Node};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, D, Next, OWN, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::operate::Fault;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use url::form;

/// The "entry list" of a FormData: names and values by turns, of which a value is a text or a File.
fn entries(mem: &Mem, r: Ref<Object>) -> Ref<Row> {
    Row::at(platform::state(mem, r))
}

/// The pairs of the list from its place `i` on.
pub fn pair_at(mem: &Mem, r: Ref<Object>, i: u32) -> Option<[Value; 2]> {
    let cells = mem.get(entries(mem, r)).cells;
    Some([cells.get(mem, 2 * i)?, cells.get(mem, 2 * i + 1)?])
}

fn pairs(mem: &Mem, r: Ref<Object>) -> Vec<[Value; 2]> {
    (0..).map_while(|i| pair_at(mem, r, i)).collect()
}

fn make(interpreter: &mut Interpreter<'_>, mem: &mut Mem, pairs: &[[Value; 2]]) -> Ref<Object> {
    let cells = List::default().extend(mem, pairs.iter().flatten().copied());
    let state = Row::value(Row::of(mem, cells));
    platform::make(interpreter, mem, Home::FormData, state)
}

/// The names whose values stand at these places.
fn found(call: &Call<'_, '_>) -> Vec<Value> {
    let name = call.text_of(0).expect("a USVString");
    let store = call.interpreter.store;
    let is_it = |pair: &[Value; 2]| text::whole(store, call.mem, pair[0]) == name;
    let all = pairs(call.mem, call.this_node()).into_iter().filter(is_it);
    all.map(|pair| pair[1]).collect()
}

/// "Create an entry" of the arguments: a Blob becomes a File, of the name that is given or `blob`.
fn entry(call: &mut Call<'_, '_>) -> [Value; 2] {
    let store = call.interpreter.store;
    let name = text_of(store, call.mem, call.given(0));
    let (value, file_name) = (call.given(1), call.given(2));
    let Some(blob) = blob::of(store, call.mem, value) else {
        return [name, text_of(store, call.mem, value)];
    };
    let Blob {
        bytes,
        kind,
        name: own,
        modified,
        ..
    } = *call.mem.get(blob);
    let is_file = own != Value::HOLE;
    if is_file && file_name == Value::HOLE {
        return [name, value];
    }
    let (new, modified) = match file_name {
        Value::HOLE => (Value::name(store.name("blob").0), None),
        given => (given, is_file.then_some(modified)),
    };
    let modified = modified.unwrap_or_else(|| call.interpreter.now(call.mem).floor());
    let file = blob::make(call.interpreter, call.mem, [bytes, kind, new], modified);
    [name, Value::object(file)]
}

/// Puts the pairs that `keeps` has in the place of the object's list.
fn retain(call: &mut Call<'_, '_>, mut keeps: impl FnMut(bool) -> Option<[Value; 2]>) {
    let name = call.text_of(0).expect("a USVString");
    let (store, this) = (call.interpreter.store, call.this_node());
    let mut kept = Vec::new();
    for pair in pairs(call.mem, this) {
        if text::whole(store, call.mem, pair[0]) == name {
            kept.extend(keeps(true));
        } else {
            kept.push(pair);
        }
    }
    kept.extend(keeps(false));
    let cells = List::default().extend(call.mem, kept.into_iter().flatten());
    let r = entries(call.mem, this);
    call.mem.edit(r).cells = cells;
}

pub const FORM_DATA: &[Built] = &[
    steps(NEW, 2, construct),
    does("append", |call| {
        let (entry, r) = (entry(call), entries(call.mem, call.this_node()));
        for part in entry {
            Row::push(call.mem, r, part);
        }
        Ok(Value::UNDEFINED)
    }),
    does("delete", |call| {
        retain(call, |_| None);
        Ok(Value::UNDEFINED)
    }),
    does("get", |call| {
        Ok(found(call).first().copied().unwrap_or(Value::NULL))
    }),
    does("getAll", |call| {
        let all = List::default().extend(call.mem, found(call));
        Ok(call.interpreter.array(call.mem, all))
    }),
    does("has", |call| Ok(Value::boolean(!found(call).is_empty()))),
    does("set", |call| {
        // It takes the place of the first of its name, and comes last where there is none.
        let mut new = Some(entry(call));
        retain(call, |_| new.take());
        Ok(Value::UNDEFINED)
    }),
];

/// `new FormData(form, submitter)`.
fn construct(s: &mut Step<'_, '_>) -> Next {
    let (form, submitter) = (s.given(0), s.given(1));
    if s.stage() == 0 && form != Value::HOLE {
        let r = node::of_value(form);
        if let Some(submitter) = submitter.as_object() {
            let states = States {
                store: s.interpreter.store,
                mem: s.mem,
            };
            if !states.submits(submitter) {
                return crate::member::next_type_error(
                    s,
                    "The specified element is not a submit button.",
                );
            }
            if states.form(submitter) != Some(r) {
                let why = "The specified element is not owned by this form element.";
                return exception::next(s, "NotFoundError", why);
            }
        }
        let submitter = submitter.as_object().map_or(Value::NULL, Value::object);
        let machine = web(s.interpreter.store).collect;
        return s.run(machine, [form, submitter], OWN, 1);
    }
    let list = match s.stage() {
        0 => Vec::new(),
        _ => match s.at(OWN).as_object() {
            Some(list) => pairs(s.mem, list),
            None => {
                let why = "The form is constructing entry list.";
                return exception::next(s, "InvalidStateError", why);
            }
        },
    };
    let made = make(s.interpreter, s.mem, &list);
    let mut call = Call {
        interpreter: s.interpreter,
        mem: s.mem,
        this: s.frame[B],
        arguments: &[],
        new_target: s.frame[D],
        callee: s.frame[A].as_object().expect("the member"),
        with: Value::HOLE,
    };
    match platform::made(&mut call, made) {
        Ok(v) => Next::Return(v),
        Err(stop) => crate::member::next(stop),
    }
}

/// "Construct the entry list" of the form in `A` with the submitter in `B` or null: a FormData that no script has, or null while the
/// form does so already.
pub fn collect(s: &mut Step<'_, '_>) -> Next {
    const LIST: usize = OWN;
    const GOT: usize = OWN + 1;
    let form = s.object(A);
    if s.stage() != 0 {
        node::control_mut(s.mem, form).set(flag::COLLECTS, false);
        // The list that the submission has is a copy of what the listeners had.
        let list = pairs(s.mem, s.object(LIST));
        let copy = make(s.interpreter, s.mem, &list);
        return Next::Return(Value::object(copy));
    }
    if node::control(s.mem, form).is_some_and(|held| held.has(flag::COLLECTS)) {
        return Next::Return(Value::NULL);
    }
    node::control_mut(s.mem, form).set(flag::COLLECTS, true);
    let submitter = s.at(B).as_object();
    let (store, all) = (s.interpreter.store, {
        let states = States {
            store: s.interpreter.store,
            mem: s.mem,
        };
        states.controls(form, States::is_submittable)
    });
    s.work.charge(all.len() as u64);
    let mut list = Vec::new();
    for r in all {
        fields(s.interpreter, s.mem, r, submitter == Some(r), &mut list);
    }
    let data = Value::object(make(s.interpreter, s.mem, &list));
    s.set(LIST, data);
    let (flags, home) = (event::flag::BUBBLES, Home::FormDataEvent);
    let given = [("formData", data)];
    let event = event::create(s.interpreter, s.mem, home, "formdata", flags, &given);
    let given = [Value::object(event), Value::object(form), Value::int(0)];
    s.run(web(store).dispatch, given, GOT, 1)
}

/// The entries of one control: step 5 of the algorithm. Chrome 159 leaves out no control in a datalist.
///
/// Residual: a form-associated custom element, whose entries it says itself, comes with custom elements.
fn fields(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    is_submitter: bool,
    list: &mut Vec<[Value; 2]>,
) {
    let store: &Store = interpreter.store;
    let states = States { store, mem };
    let named = |text: &str| Value::name(store.name(text).0);
    let is_input = |types: &[&str]| states.is_input(r, types);
    let is_button =
        states.is_one(r, &["button"]) || is_input(&["submit", "image", "button", "reset"]);
    let is_box = is_input(&["checkbox", "radio"]);
    if states.is_disabled(r)
        || is_button && !is_submitter
        || is_box && !states.is_checked(r)
        || states.is_one(r, &["object"])
    {
        return;
    }
    let name = states.value(r, "name");
    let name = name.filter(|name| text::len(store, mem, *name) > 0);
    if is_input(&["image"]) {
        let prefix = name.map(|name| format!("{}.", text::whole(store, mem, name)));
        let prefix = prefix.unwrap_or_default();
        // Where the button was clicked, which no act of a script says.
        list.extend(["x", "y"].map(|of| [named(&format!("{prefix}{of}")), named("0")]));
        return;
    }
    let Some(name) = name else {
        return;
    };
    let value = if states.is_one(r, &["select"]) {
        let options = states.options(r);
        let selected = states.selected(r, &options);
        let all = options.into_iter().zip(selected);
        let chosen: Vec<_> = all
            .filter(|(option, is)| *is && !states.is_disabled(*option))
            .map(|(option, _)| option)
            .collect();
        for option in chosen {
            let value = control::value(store, mem, option);
            list.push([name, value]);
        }
        return;
    } else if is_input(&["file"]) {
        let files = states.files(r);
        if !files.is_empty() {
            list.extend(files.into_iter().map(|file| [name, file]));
            return;
        }
        blob::nothing(interpreter, mem)
    } else if is_input(&["hidden"])
        && text::whole(store, mem, name)
            .to_string()
            .eq_ignore_ascii_case("_charset_")
    {
        named("UTF-8")
    } else {
        control::value(store, mem, r)
    };
    list.push([name, value]);
    let states = States { store, mem };
    // §4.10.19.2 "submitting element directionality", which the buttons and the boxes of input do not have.
    let has_way = states.is_one(r, &["textarea"])
        || states.is_one(r, &["input"]) && !is_box && !is_button && !states.is_input(r, &["file"]);
    let given = states.text(r, "dirname").filter(|name| !name.is_empty());
    if let Some(given) = given.filter(|_| has_way) {
        list.push([named(&given), named(way(states, r))]);
    }
}

/// HTML §3.2.6.4 "directionality" as far as the attributes `dir` say it.
///
/// Residual: `dir=auto`, whose text says it. The diff that lays text out reads the directions of characters; until then such a
/// control says `ltr`.
fn way(states: States<'_>, r: Ref<Node>) -> &'static str {
    let mut all = [r].into_iter().chain(states.ancestors(r));
    let found = all.find_map(|r| match &states.keyword(r, "dir")[..] {
        "ltr" | "auto" => Some("ltr"),
        "rtl" => Some("rtl"),
        _ => None,
    });
    found.unwrap_or("ltr")
}

/// "Normalize newlines" as a form sends them: each is a carriage return and a line feed.
fn lines(store: &Store, mem: &mut Mem, v: Value) -> Value {
    let whole = text::whole(store, mem, v);
    if !whole.units().any(|unit| matches!(unit, 0x0A | 0x0D)) {
        return v;
    }
    let mut out = Vec::new();
    let mut all = whole.units().peekable();
    while let Some(unit) = all.next() {
        match unit {
            0x0D => {
                all.next_if_eq(&0x0A);
                out.extend([0x0D, 0x0A]);
            }
            0x0A => out.extend([0x0D, 0x0A]),
            unit => out.push(unit),
        }
    }
    text::of_units(mem, &out)
}

/// What stands for a value in a form that sends texts alone: of a file its name.
fn as_text(store: &Store, mem: &Mem, v: Value) -> Value {
    match blob::of(store, mem, v) {
        Some(file) => mem.get(file).name,
        None => v,
    }
}

/// The names and the values of a form that sends texts alone, by turns in a `Row`: HTML §4.10.22.5 "convert to a list of name-value
/// pairs".
pub fn fields_of(store: &Store, mem: &mut Mem, r: Ref<Object>) -> Value {
    let mut cells = Vec::new();
    for [name, value] in pairs(mem, r) {
        let value = as_text(store, mem, value);
        cells.extend([name, value].map(|v| lines(store, mem, v)));
    }
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

/// HTML §4.10.22.8 Plain text form data.
pub fn plain(store: &Store, mem: &mut Mem, r: Ref<Object>) -> Result<Value, Fault> {
    let mut whole = Value::name(Name::EMPTY.0);
    for [name, value] in pairs(mem, r) {
        let value = as_text(store, mem, value);
        let [name, value] = [name, value].map(|v| lines(store, mem, v));
        let [equals, end] = ["=", "\r\n"].map(|text| Value::name(store.name(text).0));
        for part in [name, equals, value, end] {
            whole = text::join(store, mem, whole, part)?;
        }
    }
    Ok(body::encoded(store, mem, whole))
}

/// The "multipart/form-data boundary string" as Chrome writes it: 16 digits and letters behind its own words.
fn boundary(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789AB";
    let draws = [(); 2].map(|()| interpreter.draw_secret(mem).to_le_bytes());
    let letters = draws
        .iter()
        .flatten()
        .map(|byte| LETTERS[usize::from(byte & 63)]);
    let letters: String = letters.map(char::from).collect();
    format!("----WebKitFormBoundary{letters}")
}

/// "Multipart/form-data encoding algorithm": the bytes and the boundary.
pub fn multipart(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
) -> Result<(Value, String), Fault> {
    let (store, mark) = (interpreter.store, boundary(interpreter, mem));
    let mut whole = Value::name(Name::EMPTY.0);
    let mut put = |mem: &mut Mem, part: Value| {
        whole = text::join(store, mem, whole, part)?;
        Ok(())
    };
    let named = |text: &str| Value::name(store.name(text).0);
    for [name, value] in pairs(mem, r) {
        put(
            mem,
            named(&format!(
                "--{mark}\r\nContent-Disposition: form-data; name=\""
            )),
        )?;
        let name = lines(store, mem, name);
        let name = quoted(store, mem, name);
        put(mem, name)?;
        let Some(file) = blob::of(store, mem, value) else {
            put(mem, named("\"\r\n\r\n"))?;
            let value = lines(store, mem, value);
            let value = body::encoded(store, mem, value);
            put(mem, value)?;
            put(mem, named("\r\n"))?;
            continue;
        };
        let Blob {
            bytes, kind, name, ..
        } = *mem.get(file);
        put(mem, named("\"; filename=\""))?;
        let name = quoted(store, mem, name);
        put(mem, name)?;
        put(mem, named("\"\r\nContent-Type: "))?;
        let kind = match text::len(store, mem, kind) {
            0 => named("application/octet-stream"),
            _ => kind,
        };
        put(mem, kind)?;
        for part in [named("\r\n\r\n"), bytes, named("\r\n")] {
            put(mem, part)?;
        }
    }
    put(mem, named(&format!("--{mark}--\r\n")))?;
    Ok((whole, mark))
}

/// A name between quotes, in UTF-8.
fn quoted(store: &Store, mem: &mut Mem, v: Value) -> Value {
    let whole = text::whole(store, mem, v);
    if !whole.units().any(|unit| matches!(unit, 0x0A | 0x0D | 0x22)) {
        return body::encoded(store, mem, v);
    }
    let whole = whole.to_string();
    let whole = whole
        .replace('\n', "%0A")
        .replace('\r', "%0D")
        .replace('"', "%22");
    let whole = text::of_str(mem, &whole);
    body::encoded(store, mem, whole)
}

/// Fetch §5.3 "formData()": what the bytes of a body say that has this type, or none where they say no form.
pub fn read(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    bytes: &[u8],
    kind: &str,
) -> Option<Ref<Object>> {
    let kind = crate::mime::Mime::parse(kind)?;
    let mut list = Vec::new();
    match &kind.essence[..] {
        "application/x-www-form-urlencoded" => {
            let whole = String::from_utf8_lossy(bytes);
            for (name, value) in form::parsed(&whole) {
                list.push([text::of_str(mem, &name), text::of_str(mem, &value)]);
            }
        }
        "multipart/form-data" => parts(
            interpreter,
            mem,
            bytes,
            kind.parameter("boundary")?,
            &mut list,
        )?,
        _ => return None,
    }
    Some(make(interpreter, mem, &list))
}

/// "Multipart/form-data parser".
fn parts(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    mut rest: &[u8],
    mark: &str,
    list: &mut Vec<[Value; 2]>,
) -> Option<()> {
    let mark = format!("--{mark}");
    let decoded = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    loop {
        rest = rest.strip_prefix(mark.as_bytes())?;
        if matches!(rest, b"--" | b"--\r\n") {
            return Some(());
        }
        rest = rest.strip_prefix(b"\r\n")?;
        let (mut name, mut file_name, mut kind) = (None, None, None);
        loop {
            let end = place_of(rest, b"\r\n")?;
            let line = &rest[..end];
            rest = &rest[end + 2..];
            if line.is_empty() {
                break;
            }
            let colon = line.iter().position(|byte| *byte == b':')?;
            let value = line[colon + 1..].trim_ascii();
            match &line[..colon].to_ascii_lowercase()[..] {
                b"content-disposition" => {
                    let mut said = value.strip_prefix(b"form-data; name=\"")?;
                    let end = said.iter().position(|byte| *byte == b'"')?;
                    name = Some(unquoted(&decoded(&said[..end])));
                    said = &said[end + 1..];
                    if let Some(said) = said.strip_prefix(b"; filename=\"") {
                        let end = said.iter().position(|byte| *byte == b'"')?;
                        file_name = Some(unquoted(&decoded(&said[..end])));
                    }
                }
                b"content-type" => kind = Some(decoded(value)),
                _ => {}
            }
        }
        let end = place_of(rest, format!("\r\n{mark}").as_bytes())?;
        let bytes = &rest[..end];
        rest = &rest[end + 2..];
        let name = text::of_str(mem, &name?);
        let value = match file_name {
            None => text::of_str(mem, &decoded(bytes)),
            Some(file_name) => {
                let kind = kind.unwrap_or_else(|| "text/plain".to_owned());
                let kind = text::of_str(mem, &kind);
                let kind = blob::kind_of(interpreter.store, mem, kind);
                let own = [
                    text::of_latin1(mem, bytes),
                    kind,
                    text::of_str(mem, &file_name),
                ];
                let now = interpreter.now(mem).floor();
                Value::object(blob::make(interpreter, mem, own, now))
            }
        };
        list.push([name, value]);
    }
}

fn place_of(bytes: &[u8], part: &[u8]) -> Option<usize> {
    bytes.windows(part.len()).position(|of| of == part)
}

fn unquoted(name: &str) -> String {
    name.replace("%0A", "\n")
        .replace("%0D", "\r")
        .replace("%22", "\"")
}
