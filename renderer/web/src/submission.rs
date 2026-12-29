//! HTML §4.10.22 Form submission: what submit(), requestSubmit() and the click on a submit button do, to the navigation that comes of
//! it, which who runs the page is told as of any other.

use crate::activation;
use crate::address::{self, Resolved};
use crate::dialog;
use crate::event;
use crate::exception;
use crate::form_data;
use crate::frames;
use crate::given::Given;
use crate::headers::Headers;
use crate::history;
use crate::member::{Built, next_type_error, steps, web};
use crate::state::States;
use crate::tasks;
use crate::tree::is_connected;
use crate::url_record;
use crate::window;
use encoding::Encoding;
use renderer_content::code::Compare;
use renderer_dom::control::flag;
use renderer_dom::node::{self, Node};
use renderer_dom::{QName, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::machine::{A, B, C, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::ObjectValue;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::{self, Question};

/// The members of a form.
pub const FORM: &[Built] = &[
    steps("submit", 0, |s| {
        let given = [s.at(B), Value::NULL, Value::FALSE];
        s.run_last(web(s.interpreter.store).submit, given)
    }),
    steps("requestSubmit", 0, |s| {
        let (this, given) = (s.this_node(), s.given(0));
        let states = States {
            store: s.interpreter.store,
            mem: s.mem,
        };
        if let Some(submitter) = given.as_object() {
            if !states.submits(submitter) {
                return next_type_error(s, "The specified element is not a submit button.");
            }
            if states.form(submitter) != Some(this) {
                let why = "The specified element is not owned by this form element.";
                return exception::next(s, "NotFoundError", why);
            }
        }
        let submitter = given.as_object().map_or(Value::NULL, Value::object);
        let given = [s.at(B), submitter, Value::TRUE];
        s.run_last(web(s.interpreter.store).submit, given)
    }),
];

/// §4.10.22.3 "submit" the form in `A` by the button in `B` or null. `C`: whether its constraints and its listeners are asked, as
/// they are not by submit().
pub fn submit(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    /// The address that the form goes to.
    const TO: usize = OWN + 1;
    const LIST: usize = OWN + 2;
    /// The number of the encoding that it is sent in.
    const ENCODING: usize = OWN + 3;
    const VALID: i32 = 1;
    const ASKED: i32 = 2;
    const GOES: i32 = 3;
    const COLLECTED: i32 = 4;
    const TOLD: i32 = 5;
    const WRITTEN: i32 = 6;
    let store: &Store = s.interpreter.store;
    let (form, submitter) = (s.object(A), s.at(B).as_object());
    let raises = |s: &mut Step<'_, '_>, to| node::control_mut(s.mem, form).set(flag::SUBMITS, to);
    let has = |s: &Step<'_, '_>, bit| node::control(s.mem, form).is_some_and(|held| held.has(bit));
    match s.stage() {
        0 if !is_connected(s.mem, form) || has(s, flag::COLLECTS) => {}
        // Chrome 159 differs from §4.10.22.3 step 4: `submit()` in a sandbox without `allow-forms` still has `formdata` fired.
        0 if s.at(C) == Value::TRUE && !may_submit(s) => {}
        0 if s.at(C) != Value::TRUE => return s.to(GOES),
        0 if has(s, flag::SUBMITS) => {}
        0 => {
            raises(s, true);
            let states = States { store, mem: s.mem };
            let is_free = states.has(form, "novalidate")
                || submitter.is_some_and(|r| states.has(r, "formnovalidate"));
            if is_free {
                return s.give(GOT, Value::TRUE, VALID);
            }
            return s.run(
                web(store).validate,
                [Value::object(form), Value::TRUE],
                GOT,
                VALID,
            );
        }
        VALID if s.at(GOT) != Value::TRUE => raises(s, false),
        VALID => {
            let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
            // Chrome 159 says `composed` where a button submits.
            let flags = match submitter {
                Some(_) => flags,
                None => flags & !event::flag::COMPOSED,
            };
            let (home, given) = (Home::SubmitEvent, [("submitter", s.at(B))]);
            let event = event::create(s.interpreter, s.mem, home, "submit", flags, &given);
            let given = [Value::object(event), Value::object(form), Value::int(0)];
            return s.run(web(store).dispatch, given, GOT, ASKED);
        }
        ASKED => {
            raises(s, false);
            if s.at(GOT) == Value::TRUE && is_connected(s.mem, form) {
                return s.to(GOES);
            }
        }
        GOES if said(s, "method", "formmethod").0 == "dialog" => {
            let Some(dialog) = dialog::around(s.interpreter, s.mem, form) else {
                return Next::Return(Value::UNDEFINED);
            };
            let states = States { store, mem: s.mem };
            // Chrome 159 differs from §4.10.22.3 step 11: without a button the result is the empty text.
            let result = match submitter {
                Some(button) => states.value(button, "value").unwrap_or(Value::HOLE),
                None => Value::name(Name::EMPTY.0),
            };
            let given = [Value::object(dialog), result, Value::NULL];
            return s.run_last(web(store).raised.close_dialog, given);
        }
        GOES => {
            let encoding = Value::int(encoding_of(store, s.mem, form).number().into());
            s.set(ENCODING, encoding);
            let given = [Value::object(form), s.at(B), encoding];
            return s.run(web(store).collect, given, LIST, COLLECTED);
        }
        COLLECTED if s.at(LIST) == Value::NULL || !is_connected(s.mem, form) => {}
        COLLECTED if !may_submit(s) => {}
        COLLECTED => {
            let action = said(s, "action", "formaction").1;
            let is_empty = match action {
                Some(v) if text::has_parts(store, s.mem, v) => {
                    let whole = unknown::whole(store, s.mem, v);
                    let empty = Value::name(Name::EMPTY.0);
                    let is_empty = Question::Compare(Compare::StrictEqual, whole, empty);
                    need!(url_record::answer(s, is_empty))
                }
                Some(v) => text::len(store, s.mem, v) == 0,
                None => true,
            };
            let action = action.filter(|_| !is_empty);
            let action = action
                .unwrap_or_else(|| window::visited_value(s.interpreter, s.mem, "location.href"));
            s.set(TO, action);
            if text::has_parts(store, s.mem, action) {
                return history::tell_host(s, "action", action, GOT, TOLD);
            }
            return s.to(TOLD);
        }
        TOLD => {
            let (document, action) = (s.mem.get(form).owner(), s.at(TO));
            let Resolved::Is(to) = address::resolve(s.interpreter, s.mem, document, action) else {
                return Next::Return(Value::UNDEFINED);
            };
            s.set(TO, to);
            if !is_posted(s) || is_kind(s, "") {
                let row = form_data::fields_of(store, s.mem, s.object(LIST));
                let given = [row, s.at(ENCODING)];
                return s.run(web(store).write_form, given, GOT, WRITTEN);
            }
            return s.to(WRITTEN);
        }
        _ => {
            if let Err(gap) = plan(s, [TO, LIST, GOT, ENCODING]) {
                return Next::Gap(gap);
            }
        }
    }
    Next::Return(Value::UNDEFINED)
}

fn may_submit(s: &Step<'_, '_>) -> bool {
    frames::flags(s.interpreter, s.mem).may_submit()
}

/// What the submitter's attribute says, or else the form's: in lower case, and as it is.
fn said(s: &Step<'_, '_>, of_form: &str, of_submitter: &str) -> (String, Option<Value>) {
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    let by = s.at(B).as_object();
    let given = by.filter(|r| states.has(*r, of_submitter));
    match given {
        Some(r) => (
            states.keyword(r, of_submitter),
            states.value(r, of_submitter),
        ),
        None => {
            let form = s.object(A);
            (states.keyword(form, of_form), states.value(form, of_form))
        }
    }
}

fn is_posted(s: &Step<'_, '_>) -> bool {
    said(s, "method", "formmethod").0 == "post"
}

/// Whether the "enctype" is this one, where the empty text stands for any that is neither of the others.
fn is_kind(s: &Step<'_, '_>, kind: &str) -> bool {
    let said = said(s, "enctype", "formenctype").0;
    match &said[..] {
        "multipart/form-data" | "text/plain" => said == kind,
        _ => kind.is_empty(),
    }
}

/// §4.10.22.3 "pick an encoding for the form".
fn encoding_of(store: &Store, mem: &Mem, form: Ref<Node>) -> Encoding {
    let accepts = attributes::get(mem, form, QName::plain(store.name("accept-charset")));
    let accepts = accepts.map_or(String::new(), |v| text::whole(store, mem, v).to_string());
    // Chrome 159 divides at commas too, and calls one that has no encoder of its own by its own name.
    let mut labels = accepts.split(|c: char| c == ',' || c.is_ascii_whitespace());
    let of = labels.find_map(Encoding::of_label);
    let of = of.unwrap_or_else(|| node::encoding(mem, mem.get(form).owner()));
    match of {
        Encoding::REPLACEMENT => of,
        of => of.output(),
    }
}

/// "Plan to navigate": the request with the address of the first cell and with the list or its text, which is written in the encoding of the
/// last, and the task that sends it in the place of one that the form asked for before.
fn plan(
    s: &mut Step<'_, '_>,
    [to, list, written, encoding]: [usize; 4],
) -> Result<(), &'static str> {
    const FULL: &str = "a form of more units than a text has";
    let store: &Store = s.interpreter.store;
    let (form, mut address, list) = (s.object(A), s.at(to), s.object(list));
    let scheme = text::whole(store, s.mem, address).to_string();
    let scheme = scheme.split(':').next().expect("a first part").to_owned();
    let takes = matches!(&scheme[..], "http" | "https" | "file" | "data" | "mailto");
    let encoding = s.at(encoding).as_int().expect("its number") as u8;
    let encoding = Encoding::of_number(encoding).output();
    let mut body = None;
    if !is_posted(s) {
        if takes {
            address = with_query(s, address, written).map_err(|_| FULL)?;
        }
    } else if matches!(&scheme[..], "http" | "https") {
        body = Some(if is_kind(s, "multipart/form-data") {
            let made =
                form_data::multipart(s.interpreter, s.mem, list, encoding).map_err(|_| FULL)?;
            (made.0, format!("multipart/form-data; boundary={}", made.1))
        } else if is_kind(s, "text/plain") {
            let made = form_data::plain(store, s.mem, list, encoding).map_err(|_| FULL)?;
            (made, "text/plain".to_owned())
        } else {
            let kind = "application/x-www-form-urlencoded".to_owned();
            (s.at(written), kind)
        });
    }
    let target = s.at(B).as_object().and_then(|by| {
        let target = attributes::get(s.mem, by, QName::plain(store.name("formtarget")))?;
        Some(text::whole(store, s.mem, target).to_string())
    });
    let mut aim = activation::aim_of(s, form, target);
    (aim.download, aim.is_of_form) = (None, true);
    // §4.10.22.3 step 24.
    aim.replaces = !tasks::is_loaded(s.interpreter, s.mem) && aim.window.is_empty();
    let r = history::request(s.interpreter, s.mem, address, &aim);
    if let Some((bytes, kind)) = body {
        let headers = s.mem.get(r).headers;
        let of = s.mem.edit(r);
        (of.method, of.body) = (Value::name(store.name("POST").0), bytes);
        let [name, kind] = ["Content-Type", &kind].map(|text| Value::name(store.name(text).0));
        let added = Headers::add(store, s.mem, headers, name, kind, false);
        debug_assert!(added.is_ok(), "a type of ours is a header's value");
    }
    let before = node::control(s.mem, form).map_or(Value::HOLE, |held| held.value);
    tasks::cancel(s.mem, before, 0);
    let machine = web(store).depart;
    let source = match s.at(B).as_object() {
        Some(_) => s.at(B),
        None => Value::object(form),
    };
    let posted = if is_posted(s) {
        Value::object(list)
    } else {
        Value::NULL
    };
    let given = history::departure(s.mem, r, [source, posted]);
    let task = tasks::queue(s.interpreter, s.mem, machine, given);
    node::control_mut(s.mem, form).value = task;
    Ok(())
}

/// "Mutate action URL": the address with the text in the cell as its query.
fn with_query(
    s: &mut Step<'_, '_>,
    address: Value,
    written: usize,
) -> Result<Value, renderer_js::operate::Fault> {
    let store: &Store = s.interpreter.store;
    let whole = text::whole(store, s.mem, address).to_string();
    let count = whole.len() as u32;
    let fragment = whole.find('#').map_or(count, |at| at as u32);
    let query = whole[..fragment as usize]
        .find('?')
        .map_or(fragment, |at| at as u32);
    let before = text::cut(store, s.mem, address, 0, query);
    let behind = text::cut(store, s.mem, address, fragment, count - fragment);
    let mark = Value::name(store.name("?").0);
    let mut out = Value::name(Name::EMPTY.0);
    for part in [before, mark, s.at(written), behind] {
        out = text::join(store, s.mem, out, part)?;
    }
    Ok(out)
}
