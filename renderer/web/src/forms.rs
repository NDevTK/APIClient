//! HTML §4.10 Forms: the members of controls, of the lists of options and controls, and of a form but for its submission.

use crate::address::{self, Resolved};
use crate::blob;
use crate::collection::{self, Filter};
use crate::control::{self, Mode, mode, set_value, stepped, to_number};
use crate::editing::frame_selection;
use crate::element;
use crate::exception;
use crate::file_chooser;
use crate::focus;
use crate::frames;
use crate::given::{Given, GivenText};
use crate::member::{Act, Built, FACTORY, attribute, does, steps, type_error, web};
use crate::moment;
use crate::node::set_text_content;
use crate::platform;
use crate::select_type;
use crate::state::States;
use crate::tasks;
use crate::tree::{self, Mode as Insert, or_null};
use crate::view;
use crate::window;
use renderer_content::store::Name;
use renderer_dom::control::flag;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{Kind, QName, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Next, OWN, Step, operands};
use renderer_js::map::Map;
use renderer_js::need;
use renderer_js::object::{Class, Object, ObjectValue, tag};
use renderer_js::property;
use renderer_js::realm::Intrinsic;
use renderer_js::store::Store;
use renderer_js::text;

fn states<'a>(call: &'a Call<'_, '_>) -> States<'a> {
    States {
        store: call.interpreter.store,
        mem: call.mem,
    }
}

fn said(call: &mut Call<'_, '_>, text: &str) -> Result<Value, Stop> {
    Ok(text::of_str(call.mem, text))
}

fn invalid(call: &mut Call<'_, '_>, why: &str) -> Stop {
    exception::throw(call, "InvalidStateError", why)
}

/// Sets a content attribute of `this`.
fn put(call: &mut Call<'_, '_>, name: &str, value: Option<Value>) {
    let (this, name) = (call.this_node(), QName::plain(call.store().name(name)));
    element::change(call, this, name, value);
}

/// HTML §4.10.17.3 The `form` of a listed element.
const OWNER: Built = does("form", |call| {
    let states = states(call);
    let this = call.this_node();
    let of = match states.control(this) {
        Some("option") => states.select_of(this),
        _ => Some(this),
    };
    Ok(or_null(
        of.and_then(|of| states.form(of)).unwrap_or(Ref::NONE),
    ))
});

/// HTML §4.10.4, the labels of a control.
pub const LABELS: Built = does("labels", |call| {
    if !states(call).is_labelable(call.this_node()) {
        return Ok(Value::NULL);
    }
    collection::kept(call, "labels", Filter::Labels)
});

fn value(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let this = call.this_node();
    Ok(control::value(call.interpreter.store, call.mem, this))
}

/// The getter of `action` and of `formAction`.
fn action(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let given = states(call).value(call.this_node(), name);
    let given = given.filter(|v| text::len(call.interpreter.store, call.mem, *v) > 0);
    let document = call.mem.get(call.this_node()).owner();
    let Some(given) = given else {
        let address = node::address(call.mem, document);
        return Ok(if address == Value::HOLE {
            Value::name(call.store().name("about:blank").0)
        } else {
            address
        });
    };
    Ok(
        match address::resolve(call.interpreter, call.mem, document, given) {
            Resolved::Is(address) => address,
            Resolved::Bad => given,
        },
    )
}

const FORM_ACTION: Built = attribute(
    "formAction",
    |call| action(call, "formaction"),
    |call| {
        let given = call.given(0);
        put(call, "formaction", Some(given));
        Ok(Value::UNDEFINED)
    },
);

fn kind(call: &Call<'_, '_>) -> String {
    states(call).input_type(call.this_node())
}

/// The number that the value of an input says.
fn as_number(call: &Call<'_, '_>) -> Option<f64> {
    let states = states(call);
    let this = call.this_node();
    to_number(&states.input_type(this), &states.input_value(this))
}

fn set_number(call: &mut Call<'_, '_>, to: f64) {
    let text = control::of_number(&kind(call), to);
    write(call, &text);
}

fn write(call: &mut Call<'_, '_>, text: &str) {
    let (this, value) = (call.this_node(), text::of_str(call.mem, text));
    let was = frame_selection::in_field(call.interpreter.store, call.mem, this);
    set_value(call.mem, this, value);
    frame_selection::forget(call.interpreter, call.mem, this, was);
}

/// Forgets where the selection of a text control is, or puts it there.
fn step_by(call: &mut Call<'_, '_>, sign: f64) -> Result<Value, Stop> {
    let by = call.number(0) * sign;
    if matches!(&kind(call)[..], kind if to_number(kind, "").is_none() && !is_numeric(kind)) {
        return Err(invalid(call, "This form element is not steppable."));
    }
    match stepped(states(call), call.this_node(), by) {
        None => Err(invalid(
            call,
            "This form element does not have an allowed value step.",
        )),
        Some(to) => {
            if let Some(to) = to.filter(|_| by != 0.0) {
                set_number(call, to);
            }
            Ok(Value::UNDEFINED)
        }
    }
}

fn is_numeric(kind: &str) -> bool {
    matches!(
        kind,
        "number" | "range" | "date" | "month" | "week" | "time" | "datetime-local"
    )
}

pub const INPUT: &[Built] = &[
    OWNER,
    LABELS,
    steps("showPicker", 0, show_picker),
    FORM_ACTION,
    attribute("value", value, |call| {
        let (this, given) = (call.this_node(), call.text_or_empty(0));
        match mode(&kind(call)) {
            Mode::Value => {
                let states = states(call);
                let before = states.input_value(this);
                let whole = text::whole(states.store, states.mem, given).to_string();
                let clean = states.sanitized(this, &whole);
                let now = clean.as_deref().unwrap_or(&whole).to_owned();
                let given = match clean {
                    Some(clean) => text::of_str(call.mem, &clean),
                    None => given,
                };
                let was = frame_selection::in_field(call.interpreter.store, call.mem, this);
                set_value(call.mem, this, given);
                if now != before {
                    frame_selection::forget(call.interpreter, call.mem, this, was);
                }
            }
            Mode::Default | Mode::DefaultOn => put(call, "value", Some(given)),
            Mode::Filename => {
                if text::len(call.interpreter.store, call.mem, given) > 0 {
                    let why = "This input element accepts a filename, which may only be programmatically set to the empty string.";
                    return Err(invalid(call, why));
                }
                blob::empty(
                    call.mem,
                    node::control(call.mem, this).map(|held| held.value),
                );
                Changes::note(call.mem, this);
            }
        }
        Ok(Value::UNDEFINED)
    }),
    // §4.10.5.4 "files": of a control of files its list, which stays one object until another is set.
    attribute(
        "files",
        |call| {
            let this = call.this_node();
            if !states(call).is_input(this, &["file"]) {
                return Ok(Value::NULL);
            }
            let kept = node::control(call.mem, this).map(|held| held.value);
            if let Some(kept) = kept.filter(|kept| *kept != Value::HOLE) {
                return Ok(kept);
            }
            let made = blob::list(call.interpreter, call.mem, &[]);
            node::control_mut(call.mem, this).value = made;
            Ok(made)
        },
        |call| {
            let (this, given) = (call.this_node(), call.given(0));
            if states(call).is_input(this, &["file"]) && given != Value::NULL {
                node::control_mut(call.mem, this).value = given;
                Changes::note(call.mem, this);
            }
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "checked",
        |call| {
            let is = states(call).is_checked(call.this_node());
            Ok(Value::boolean(is))
        },
        |call| {
            let (this, to) = (call.this_node(), call.given(0) == Value::TRUE);
            control::check(call.interpreter.store, call.mem, this, to, true);
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "indeterminate",
        |call| {
            let held = node::control(call.mem, call.this_node());
            let is = held.is_some_and(|held| held.has(flag::INDETERMINATE));
            Ok(Value::boolean(is))
        },
        |call| {
            let (this, to) = (call.this_node(), call.given(0) == Value::TRUE);
            node::control_mut(call.mem, this).set(flag::INDETERMINATE, to);
            Changes::note(call.mem, this);
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "valueAsNumber",
        |call| Ok(Value::number(as_number(call).unwrap_or(f64::NAN))),
        |call| {
            let to = call.number(0);
            if to.is_infinite() {
                return Err(type_error(call, "The value provided is infinite."));
            }
            if !is_numeric(&kind(call)) {
                let why = "This input element does not support Number values.";
                return Err(invalid(call, why));
            }
            if to.is_nan() {
                write(call, "");
            } else {
                set_number(call, to);
            }
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "valueAsDate",
        |call| {
            let kind = kind(call);
            let number = as_number(call).filter(|_| is_dated(&kind));
            let Some(number) = number else {
                return Ok(Value::NULL);
            };
            let above = Intrinsic::DatePrototype;
            let above = call.interpreter.intrinsic(call.mem, above);
            let own = [Value::number(moment::to_date(&kind, number))];
            let made = call
                .interpreter
                .object_of(call.mem, Class::Date, above, &own);
            Ok(Value::object(made))
        },
        |call| {
            let kind = kind(call);
            if !is_dated(&kind) {
                let why = "This input element does not support Date values.";
                return Err(invalid(call, why));
            }
            let Some(given) = call.given(0).as_object() else {
                write(call, "");
                return Ok(Value::UNDEFINED);
            };
            let of = call.mem.get(given);
            if !of.is(Class::Date) {
                return Err(type_error(call, "The provided value is not a Date."));
            }
            let time = of.own_cell(0).as_number().unwrap_or(f64::NAN);
            if time.is_nan() {
                write(call, "");
            } else {
                set_number(call, moment::of_date(&kind, time));
            }
            Ok(Value::UNDEFINED)
        },
    ),
    does("stepUp", |call| step_by(call, 1.0)),
    does("stepDown", |call| step_by(call, -1.0)),
    does("list", |call| {
        let states = states(call);
        let this = call.this_node();
        let found = states.suggestions(this);
        Ok(or_null(found.unwrap_or(Ref::NONE)))
    }),
    does("select", |call| {
        let states = states(call);
        match states.is_input(call.this_node(), &["hidden"]) {
            true => Ok(Value::UNDEFINED),
            false => choose_all(call),
        }
    }),
    selection(
        "selectionStart",
        |call| Ok(number(selected(call).map(|of| of.0))),
        |call| set_edge(call, true),
    ),
    selection(
        "selectionEnd",
        |call| Ok(number(selected(call).map(|of| of.1))),
        |call| set_edge(call, false),
    ),
    selection("selectionDirection", direction, set_direction),
    does("setSelectionRange", set_range),
    does("setRangeText", set_range_text),
];

fn is_dated(kind: &str) -> bool {
    matches!(kind, "date" | "month" | "week" | "time")
}

const fn selection(
    name: &'static str,
    get: fn(&mut Call<'_, '_>) -> Result<Value, Stop>,
    set: fn(&mut Call<'_, '_>) -> Result<Value, Stop>,
) -> Built {
    attribute(name, get, set)
}

fn number(v: Option<u32>) -> Value {
    v.map_or(Value::NULL, |v| Value::number(f64::from(v)))
}

/// HTML §4.10.20: the units of a text control that has a selection, or none.
fn units(call: &Call<'_, '_>) -> Option<Vec<u16>> {
    let (states, this) = (states(call), call.this_node());
    const TYPES: [&str; 5] = ["text", "search", "tel", "url", "password"];
    let has = states.is_one(this, &["textarea"]) || states.is_input(this, &TYPES);
    has.then(|| states.written_in(this))
}

fn selected(call: &Call<'_, '_>) -> Option<(u32, u32)> {
    let length = units(call)?.len() as u32;
    Some(states(call).chosen(call.this_node(), length))
}

/// "Set the selection range", with the events of that.
fn choose_range(call: &mut Call<'_, '_>, field: Ref<Node>, at: (u32, u32), way: u16) {
    let is_back = way == flag::BACKWARD;
    if frame_selection::choose(call.interpreter, call.mem, field, at, is_back) {
        let machine = web(call.interpreter.store).selected;
        tasks::queue(call.interpreter, call.mem, machine, [Value::object(field)]);
    }
}

/// select(), by which the control has the focus too, whatever its type: Blink's TextControlElement::select.
fn choose_all(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let this = call.this_node();
    let has_text = frame_selection::takes(states(call), this);
    if has_text {
        let length = states(call).written_in(this).len() as u32;
        choose_range(call, this, (0, length), 0);
    }
    let page = window::document(call.interpreter, call.mem);
    if renderer_dom::focus::focused(call.mem, page) == Some(this) {
        if has_text {
            frame_selection::enters(call.interpreter, call.mem, this);
        }
        return Ok(Value::UNDEFINED);
    }
    let given = [
        Value::object(this),
        Value::int(focus::SCRIPTED | focus::SCROLLS),
    ];
    let machine = web(call.interpreter.store).refocus;
    Err(Stop::Run(machine, operands(given)))
}

const NO_SELECTION: &str = "does not support selection.";

fn refuse_selection(call: &mut Call<'_, '_>) -> Stop {
    let why = format!("The input element's type ('{}') {NO_SELECTION}", kind(call));
    invalid(call, &why)
}

fn set_edge(call: &mut Call<'_, '_>, is_start: bool) -> Result<Value, Stop> {
    let Some((start, end)) = selected(call) else {
        return Err(refuse_selection(call));
    };
    let length = units(call).map_or(0, |units| units.len() as u32);
    let to = call.given(0).as_number().unwrap_or(0.0) as u32;
    let to = to.min(length);
    let at = if is_start {
        (to, end.max(to))
    } else {
        (start.min(to), to)
    };
    let direction = way(call);
    let this = call.this_node();
    choose_range(call, this, at, direction);
    Ok(Value::UNDEFINED)
}

fn way(call: &Call<'_, '_>) -> u16 {
    let held = node::control(call.mem, call.this_node());
    held.map_or(0, |held| held.flags & (flag::FORWARD | flag::BACKWARD))
}

fn direction(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    if units(call).is_none() {
        return Ok(Value::NULL);
    }
    let said = match way(call) {
        flag::FORWARD => "forward",
        flag::BACKWARD => "backward",
        _ => "forward",
    };
    Ok(Value::name(call.store().name(said).0))
}

fn way_of(call: &Call<'_, '_>, i: usize) -> u16 {
    match call.text_of(i).map(|way| way.to_string()).as_deref() {
        Some("forward") => flag::FORWARD,
        Some("backward") => flag::BACKWARD,
        _ => 0,
    }
}

fn set_direction(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let Some(at) = selected(call) else {
        return Err(refuse_selection(call));
    };
    let (this, way) = (call.this_node(), way_of(call, 0));
    choose_range(call, this, at, way);
    Ok(Value::UNDEFINED)
}

fn set_range(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let Some(units) = units(call) else {
        return Err(refuse_selection(call));
    };
    let length = units.len() as u32;
    let [start, end] = [0, 1].map(|i| (call.number(i) as u32).min(length));
    let (this, way) = (call.this_node(), way_of(call, 2));
    choose_range(call, this, (start.min(end), end), way);
    Ok(Value::UNDEFINED)
}

fn set_range_text(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (Some(mut units), Some((from, to))) = (units(call), selected(call)) else {
        return Err(refuse_selection(call));
    };
    let new: Vec<u16> = text::units(call.store(), call.mem, call.given(0));
    let length = units.len() as u32;
    let (mut start, mut end) = (from, to);
    if call.given(1) != Value::HOLE {
        [start, end] = [1, 2].map(|i| call.number(i) as u32);
        if start > end {
            let why = format!(
                "The provided start value ({start}) is larger than the provided end value ({end})."
            );
            return Err(exception::throw(call, "IndexSizeError", &why));
        }
    }
    (start, end) = (start.min(length), end.min(length));
    units.splice(start as usize..end as usize, new.iter().copied());
    let new_end = start + new.len() as u32;
    let moves = |at: u32, is_start: bool| {
        if at > end {
            at + new_end - end
        } else if at > start {
            if is_start { start } else { new_end }
        } else {
            at
        }
    };
    let mode = call
        .text_of(3)
        .map_or("preserve".to_owned(), |mode| mode.to_string());
    let at = match &mode[..] {
        "select" => (start, new_end),
        "start" => (start, start),
        "end" => (new_end, new_end),
        _ => (moves(from, true), moves(to, false)),
    };
    let (this, value) = (call.this_node(), text::of_units(call.mem, &units));
    set_value(call.mem, this, value);
    choose_range(call, this, at, 0);
    Ok(Value::UNDEFINED)
}

pub const TEXT_AREA: &[Built] = &[
    OWNER,
    LABELS,
    does("type", |call| {
        Ok(Value::name(call.store().name("textarea").0))
    }),
    Built {
        name: "defaultValue",
        does: Act::Now(|call| {
            let text = states(call).child_text(call.this_node());
            said(call, &text)
        }),
        sets: Some(Act::Steps(0, set_text_content)),
    },
    attribute("value", value, |call| {
        let (this, given) = (call.this_node(), call.text_or_empty(0));
        let before = states(call).area_value(this);
        let was = frame_selection::in_field(call.interpreter.store, call.mem, this);
        set_value(call.mem, this, given);
        if states(call).area_value(this) != before {
            frame_selection::forget(call.interpreter, call.mem, this, was);
        }
        Ok(Value::UNDEFINED)
    }),
    does("textLength", |call| {
        let length = units(call).map_or(0, |units| units.len());
        Ok(Value::number(length as f64))
    }),
    does("select", choose_all),
    selection(
        "selectionStart",
        |call| Ok(number(selected(call).map(|of| of.0))),
        |call| set_edge(call, true),
    ),
    selection(
        "selectionEnd",
        |call| Ok(number(selected(call).map(|of| of.1))),
        |call| set_edge(call, false),
    ),
    selection("selectionDirection", direction, set_direction),
    does("setSelectionRange", set_range),
    does("setRangeText", set_range_text),
];

pub const BUTTON: &[Built] = &[
    OWNER,
    LABELS,
    FORM_ACTION,
    does("type", |call| {
        let kind = states(call).button_type(call.this_node());
        Ok(Value::name(call.store().name(kind).0))
    }),
];

pub const OUTPUT: &[Built] = &[
    OWNER,
    LABELS,
    does("type", |call| {
        Ok(Value::name(call.store().name("output").0))
    }),
    // The default value lies in the control's own once `value` was set: HTML §4.10.12 "default value override".
    Built {
        name: "defaultValue",
        does: Act::Now(|call| {
            let this = call.this_node();
            let held = node::control(call.mem, this).map(|held| held.value);
            match held.filter(|v| *v != Value::HOLE) {
                Some(value) => Ok(value),
                None => descendants(call),
            }
        }),
        sets: Some(Act::Steps(0, |s| {
            let this = s.object(B);
            let held = node::control(s.mem, this).map(|held| held.value);
            if held.is_none_or(|v| v == Value::HOLE) {
                return set_text_content(s);
            }
            let given = s.given(0);
            node::control_mut(s.mem, this).value = given;
            Next::Return(Value::UNDEFINED)
        })),
    },
    Built {
        name: "value",
        does: Act::Now(descendants),
        sets: Some(Act::Steps(0, |s| {
            let this = s.object(B);
            let held = node::control(s.mem, this).map(|held| held.value);
            if held.is_none_or(|v| v == Value::HOLE) {
                let states = States {
                    store: s.interpreter.store,
                    mem: s.mem,
                };
                let old = states.descendant_text(this);
                let old = text::of_str(s.mem, &old);
                node::control_mut(s.mem, this).value = old;
            }
            set_text_content(s)
        })),
    },
];

fn descendants(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let text = states(call).descendant_text(call.this_node());
    said(call, &text)
}

pub const FIELD_SET: &[Built] = &[
    OWNER,
    does("type", |call| {
        Ok(Value::name(call.store().name("fieldset").0))
    }),
    does("elements", |call| {
        collection::kept(call, "elements", Filter::Fields)
    }),
];

pub const LEGEND: &[Built] = &[does("form", |call| {
    let (states, this) = (states(call), call.this_node());
    let set = states
        .parent(this)
        .filter(|r| states.is_one(*r, &["fieldset"]));
    let form = set.and_then(|set| states.form(set));
    Ok(or_null(form.unwrap_or(Ref::NONE)))
})];

pub const LABEL: &[Built] = &[
    does("control", |call| {
        let control = states(call).labeled(call.this_node());
        Ok(or_null(control.unwrap_or(Ref::NONE)))
    }),
    does("form", |call| {
        let states = states(call);
        let control = states.labeled(call.this_node());
        let form = control.filter(|r| states.is_listed(*r));
        let form = form.and_then(|control| states.form(control));
        Ok(or_null(form.unwrap_or(Ref::NONE)))
    }),
];

pub const DATA_LIST: &[Built] = &[does("options", |call| {
    let names = [Name::OPTION; 2].map(|name| Value::name(name.0));
    collection::kept_of(call, "options", Filter::Html, names, &[])
})];

pub const OPTION: &[Built] = &[
    OWNER,
    does(FACTORY, |call| {
        let (store, document) = (
            call.interpreter.store,
            window::document(call.interpreter, call.mem),
        );
        let name = QName::html(Name::OPTION);
        let r = node::element(store, call.mem, document, name, Ref::NONE, 0);
        if text::len(store, call.mem, call.given(0)) > 0 {
            let data = node::text(call.mem, document, call.given(0));
            node::link(call.mem, r, data, Ref::NONE);
        }
        if call.given(1) != Value::HOLE {
            let name = QName::plain(store.name("value"));
            attributes::set(store, call.mem, r, name, call.given(1));
        }
        if call.given(2) == Value::TRUE {
            let name = QName::plain(store.name("selected"));
            attributes::set(store, call.mem, r, name, Value::name(Name::EMPTY.0));
        }
        control::choose(store, call.mem, r, call.given(3) == Value::TRUE);
        node::control_mut(call.mem, r).set(flag::DIRTY, false);
        platform::made(call, r)
    }),
    does("value", value),
    does("label", |call| {
        let (states, this) = (states(call), call.this_node());
        let label = states.option_label(this);
        said(call, &label)
    }),
    Built {
        name: "text",
        does: Act::Now(|call| {
            let text = states(call).option_text(call.this_node());
            said(call, &text)
        }),
        sets: Some(Act::Steps(0, set_text_content)),
    },
    attribute(
        "selected",
        |call| {
            let is = states(call).is_selected(call.this_node());
            Ok(Value::boolean(is))
        },
        |call| {
            let (this, to) = (call.this_node(), call.given(0) == Value::TRUE);
            control::choose(call.interpreter.store, call.mem, this, to);
            if to {
                select_type::is_chosen(call.interpreter, call.mem, this, false);
            }
            Ok(Value::UNDEFINED)
        },
    ),
    does("index", |call| {
        let (states, this) = (states(call), call.this_node());
        let place = states.select_of(this).and_then(|select| {
            let options = states.options(select);
            options.iter().position(|option| *option == this)
        });
        Ok(Value::int(place.unwrap_or(0) as i32))
    }),
];

/// The select that `this` is or whose options it has.
fn select_of(mem: &Mem, this: Ref<Object>) -> Ref<Node> {
    if mem.get(this).is_node() {
        this
    } else {
        collection::root_of(mem, this)
    }
}

fn options(call: &Call<'_, '_>) -> (Ref<Node>, Vec<Ref<Node>>) {
    let select = select_of(call.mem, call.this_node());
    (select, states(call).options(select))
}

const LENGTH: Built = Built {
    name: "length",
    does: Act::Now(|call| Ok(Value::int(options(call).1.len() as i32))),
    sets: Some(Act::Steps(0, |s| {
        let to = s.given(0).as_number().unwrap_or(0.0);
        let (this, store) = (s.object(B), s.interpreter.store);
        let select = select_of(s.mem, this);
        let all = States { store, mem: s.mem }.options(select);
        for option in all.iter().skip(to as usize) {
            tree::remove(s.interpreter.store, s.mem, *option);
        }
        // Chrome 159 and the standard have the same bound.
        if to <= all.len() as f64 || to > 100_000.0 {
            return Next::Return(Value::UNDEFINED);
        }
        let count = to as usize - all.len();
        let how = tree::does(s, Insert::InsertUnchecked);
        append(s, select, count, None, how)
    })),
};

/// Puts so many empty options at the end of a select, and then the one that is given.
/// `how`: the fifth operand of `insert`.
fn append(
    s: &mut Step<'_, '_>,
    select: Ref<Node>,
    count: usize,
    last: Option<Ref<Node>>,
    how: Value,
) -> Next {
    let (store, document) = (s.interpreter.store, s.mem.get(select).owner());
    let all = node::fragment(s.mem, document, QName::plain(Name::EMPTY));
    for _ in 0..count {
        let name = QName::html(Name::OPTION);
        let new = node::element(store, s.mem, document, name, Ref::NONE, 0);
        node::link(s.mem, all, new, Ref::NONE);
    }
    if let Some(last) = last {
        if !s.mem.get(last).parent().is_none() {
            tree::remove(s.interpreter.store, s.mem, last);
        }
        node::link(s.mem, all, last, Ref::NONE);
    }
    s.work.charge(count as u64);
    let given = [
        Value::object(all),
        Value::object(select),
        Value::NULL,
        Value::UNDEFINED,
        how,
    ];
    s.run_last(crate::member::web(store).insert, given)
}

const SELECTED_INDEX: Built = attribute(
    "selectedIndex",
    |call| {
        let (select, options) = options(call);
        let selected = states(call).selected(select, &options);
        let place = selected.iter().position(|is| *is);
        Ok(Value::int(place.map_or(-1, |place| place as i32)))
    },
    |call| {
        let to = call.number(0);
        let (select, options) = options(call);
        let chosen = (to >= 0.0).then(|| options.get(to as usize).copied());
        let chosen: Vec<Ref<Node>> = chosen.flatten().into_iter().collect();
        chooses(call, select, &chosen);
        Ok(Value::UNDEFINED)
    },
);

const ADD: Built = steps("add", 0, |s| {
    let (this, new, before) = (s.object(B), s.given_node(0), s.given(1));
    let (select, store) = (select_of(s.mem, this), s.interpreter.store);
    let before = match before.as_number() {
        Some(place) => {
            let all = States { store, mem: s.mem }.options(select);
            (place >= 0.0)
                .then(|| all.get(place as usize).copied())
                .flatten()
        }
        None => node::of_value(before).some(),
    };
    let Some(before) = before else {
        return tree::insert_last(s, new, select, Ref::NONE, Value::UNDEFINED, Insert::Insert);
    };
    let mut above = before;
    while let Some(next) = s.mem.get(above).parent().some().filter(|_| above != select) {
        above = next;
    }
    // The standard has a NotFoundError for one that is not in the select; Chrome 159 does nothing.
    if above != select || before == select || before == new {
        return Next::Return(Value::UNDEFINED);
    }
    let parent = s.mem.get(before).parent();
    tree::insert_last(s, new, parent, before, Value::UNDEFINED, Insert::Insert)
});

/// remove(index), and of a select the remove() of any element.
fn remove(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let gone = match call.given(0) {
        Value::HOLE => Some(call.this_node()),
        _ => {
            let place = call.number(0);
            let all = options(call).1;
            (place >= 0.0)
                .then(|| all.get(place as usize).copied())
                .flatten()
        }
    };
    if let Some(gone) = gone.filter(|gone| !call.mem.get(*gone).parent().is_none()) {
        tree::remove(call.interpreter.store, call.mem, gone);
    }
    Ok(Value::UNDEFINED)
}

pub const OPTIONS: &[Built] = &[LENGTH, SELECTED_INDEX, ADD, does("remove", remove)];

/// §4.10.5.4 `showPicker()` of an input and §4.10.7 of a select. The picker lives in a window of the browser's own over the page.
fn show_picker(s: &mut Step<'_, '_>) -> Next {
    let field = s.object(B);
    let own = frames::current(s.interpreter, s.mem);
    let top = frames::ancestors(s.interpreter, s.mem, own).pop();
    let is_own = top.is_none_or(|top| {
        let own = window::origin(s.interpreter, s.mem);
        let text = |of| text::whole(s.interpreter.store, s.mem, of).to_string();
        text(own) == text(top) && text(own) != "null"
    });
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    let is_input = states.is_one(field, &["input"]);
    let is_own = is_own || states.is_input(field, &["color", "file"]);
    let why = if !is_own {
        Some(("SecurityError", "called from cross-origin iframe."))
    } else if states.is_disabled(field) || states.is_locked(field) {
        Some(("InvalidStateError", "cannot be used on immutable controls."))
    } else if !window::is_active(s.interpreter, s.mem) {
        Some(("NotAllowedError", "requires user activation."))
    } else if !is_input && need!(view::asked(s, field, |view| view.is_shown(field))) != Some(true) {
        Some(("NotSupportedError", "requires the select is rendered."))
    } else {
        None
    };
    if let Some((name, why)) = why {
        let whose = if is_input { "HTMLInputElement::" } else { "" };
        return exception::next(s, name, &format!("{whose}showPicker() {why}"));
    }
    window::is_used(s.interpreter, s.mem);
    let store = s.interpreter.store;
    if file_chooser::has(States { store, mem: s.mem }, field) {
        file_chooser::opens(s.interpreter, s.mem, field);
        return Next::Return(Value::UNDEFINED);
    }
    s.run_last(
        web(s.interpreter.store).picker_opens,
        [Value::object(field), Value::FALSE],
    )
}

pub const SELECT: &[Built] = &[
    OWNER,
    LABELS,
    LENGTH,
    SELECTED_INDEX,
    ADD,
    does("remove", remove),
    steps("showPicker", 0, show_picker),
    does("type", |call| {
        let many = states(call).has(call.this_node(), "multiple");
        let kind = if many {
            "select-multiple"
        } else {
            "select-one"
        };
        Ok(Value::name(call.store().name(kind).0))
    }),
    does("options", |call| {
        collection::kept(call, "options", Filter::Options)
    }),
    does("selectedOptions", |call| {
        collection::kept(call, "selectedOptions", Filter::Selected)
    }),
    does("item", |call| {
        let place = call.number(0);
        let found = options(call).1.get(place as usize).copied();
        Ok(or_null(found.unwrap_or(Ref::NONE)))
    }),
    does("namedItem", |call| {
        let name = call
            .text_of(0)
            .map_or(String::new(), |name| name.to_string());
        let (states, all) = (states(call), options(call).1);
        let is = |r: &Ref<Node>, of| states.text(*r, of).as_ref() == Some(&name);
        let found = all.into_iter().find(|r| is(r, "id") || is(r, "name"));
        let found = found.filter(|_| !name.is_empty());
        Ok(or_null(found.unwrap_or(Ref::NONE)))
    }),
    attribute("value", value, |call| {
        let given = call.text_or_empty(0);
        let given = text::whole(call.interpreter.store, call.mem, given).to_string();
        let (select, options) = options(call);
        let is = |r: &Ref<Node>| states(call).option_value(*r) == given;
        let chosen: Vec<Ref<Node>> = options.into_iter().find(is).into_iter().collect();
        chooses(call, select, &chosen);
        Ok(Value::UNDEFINED)
    }),
];

/// The setters of a select's `value` and `selectedIndex`: this option is selected, or none.
fn chooses(call: &mut Call<'_, '_>, select: Ref<Node>, chosen: &[Ref<Node>]) {
    control::select(call.interpreter.store, call.mem, select, chosen);
    if let Some(chosen) = chosen.first() {
        select_type::is_chosen(call.interpreter, call.mem, *chosen, true);
    }
}

/// Web IDL §3.9.11 "invoke an indexed property setter" of a select or of its options: HTML §4.10.7 "set the value of a new indexed
/// property". The object, the index and the value.
pub fn write_index(s: &mut Step<'_, '_>, this: Ref<Object>, index: u32, value: Value) -> Next {
    let (select, store) = (select_of(s.mem, this), s.interpreter.store);
    let states = States { store, mem: s.mem };
    let all = states.options(select);
    let old = all.get(index as usize).copied();
    if matches!(value, Value::NULL | Value::UNDEFINED) {
        if let Some(old) = old {
            tree::remove(s.interpreter.store, s.mem, old);
        }
        return Next::Return(Value::UNDEFINED);
    }
    let is_option = |r: &Ref<Object>| {
        let node = s.mem.get(*r);
        node.is_node() && node.is_a(Kind::Element) && states.is_one(*r, &["option"])
    };
    let Some(new) = value.as_object().filter(is_option) else {
        let of = if this == select {
            "HTMLSelectElement"
        } else {
            "HTMLOptionsCollection"
        };
        return s.type_error(&format!(
            "Failed to set an indexed property [{index}] on '{of}': parameter 2 is not of type 'HTMLOptionElement'."
        ));
    };
    match old {
        Some(old) if old == new => Next::Return(Value::UNDEFINED),
        Some(old) => {
            // A box that drops down takes the first of the others as the one that was selected goes.
            if states.selected(select, &all)[index as usize] && !states.has(select, "multiple") {
                let is_free = |r: &&Ref<Node>| **r != old && !states.is_disabled(**r);
                let first: Vec<Ref<Node>> = all.iter().find(is_free).copied().into_iter().collect();
                control::select(store, s.mem, select, &first);
            }
            let parent = s.mem.get(old).parent();
            let given = [
                Value::object(new),
                Value::object(parent),
                Value::object(old),
                Value::UNDEFINED,
                Value::int(Insert::Replace as i32),
            ];
            s.run_last(crate::member::web(store).insert, given)
        }
        // As many as Chrome 159 makes: the bound of `length`.
        None if index as usize > all.len() && index >= 100_000 => Next::Return(Value::UNDEFINED),
        None => {
            let how = Value::int(Insert::InsertUnchecked as i32);
            append(s, select, index as usize - all.len(), Some(new), how)
        }
    }
}

pub const FORM: &[Built] = &[
    does("elements", |call| {
        collection::kept(call, "elements", Filter::Controls)
    }),
    does("length", |call| {
        let states = states(call);
        let count = states.controls(call.this_node(), is_shown).len();
        Ok(Value::int(count as i32))
    }),
    attribute(
        "action",
        |call| action(call, "action"),
        |call| {
            let given = call.given(0);
            put(call, "action", Some(given));
            Ok(Value::UNDEFINED)
        },
    ),
    steps("reset", 1, |s| {
        let this = s.object(B);
        s.run_last(
            crate::member::web(s.interpreter.store).reset,
            [Value::object(this)],
        )
    }),
];

/// What `elements` has: the listed elements, "except input elements whose type attribute is in the Image Button state".
pub fn is_shown(states: States<'_>, r: Ref<Node>) -> bool {
    states.is_listed(r) && !states.is_input(r, &["image"])
}

/// HTML §4.10.23 "reset a form element" in `A`: `reset`, which may be canceled, and then each of its controls.
pub fn reset(s: &mut Step<'_, '_>) -> Next {
    use crate::event::{self, flag as event_flag};
    let (form, store) = (s.object(renderer_js::machine::A), s.interpreter.store);
    if s.stage() == 0 {
        let flags = event_flag::BUBBLES | event_flag::CANCELABLE;
        let home = renderer_idl::Home::Event;
        let event = event::create(s.interpreter, s.mem, home, "reset", flags, &[]);
        let given = [Value::object(event), Value::object(form), Value::int(0)];
        return s.run(crate::member::web(store).dispatch, given, OWN, 1);
    }
    if s.at(OWN) != Value::TRUE {
        return Next::Return(Value::UNDEFINED);
    }
    let all = States { store, mem: s.mem }.controls(form, States::is_listed);
    s.work.charge(all.len() as u64);
    for r in all {
        control::reset(store, s.mem, r);
        let held = node::control(s.mem, r).map(|held| held.value);
        debug_assert!(
            held.is_none_or(|v| v == Value::HOLE),
            "the value is the attribute's"
        );
    }
    Next::Return(Value::UNDEFINED)
}

/// RadioNodeList's `value`: HTML §2.6.4.2.
pub const RADIOS: &[Built] = &[attribute(
    "value",
    |call| {
        let checked = radios(call)
            .into_iter()
            .find(|r| states(call).is_checked(*r));
        match checked {
            Some(r) => Ok(control::value(call.interpreter.store, call.mem, r)),
            None => Ok(Value::name(Name::EMPTY.0)),
        }
    },
    |call| {
        let given = call
            .text_of(0)
            .map_or(String::new(), |given| given.to_string());
        let all = radios(call);
        let is = |r: &Ref<Node>| states(call).input_value(*r) == given;
        if let Some(found) = all.into_iter().find(is) {
            control::check(call.interpreter.store, call.mem, found, true, true);
        }
        Ok(Value::UNDEFINED)
    },
)];

fn radios(call: &mut Call<'_, '_>) -> Vec<Ref<Node>> {
    let (this, store) = (call.this_node(), call.interpreter.store);
    let mut all = Vec::new();
    while let Some(r) = collection::item(store, call.mem, this, all.len() as u32).some() {
        all.push(r);
    }
    all.retain(|r| states(call).is_input(*r, &["radio"]));
    all
}

/// The control or the controls that go by a name in a form or in its `elements`: HTML §2.6.4.2 "namedItem(name)" and §4.10.3 "the
/// supported property names" of a form.
pub fn named(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    form: Ref<Node>,
    name: Name,
    is_form: bool,
) -> Option<Value> {
    let store: &Store = interpreter.store;
    if name == Name::EMPTY {
        return None;
    }
    let past = is_form.then(|| past_name(store, mem, form, name)).flatten();
    // Pages read keys of their own of a form, which no control has for a name.
    if past.is_none() && !node::has_name(store, mem, mem.get(form).owner(), name) {
        return None;
    }
    let states = States { store, mem };
    let is = |r: &Ref<Node>| {
        [Name::ID, Name::NAME].iter().any(|of| {
            let value = attributes::get(states.mem, *r, QName::plain(*of));
            value.is_some_and(|value| match value.as_name() {
                Some(value) => value == name.0,
                None => text::whole(store, states.mem, value) == *store.text(name),
            })
        })
    };
    let within = |root| {
        let all = states.tree(root);
        all.filter(|r| states.mem.get(*r).is_a(Kind::Element) && is(r))
    };
    let mut all: Vec<_> = within(states.root(form))
        .filter(|r| is_shown(states, *r) && states.form(*r) == Some(form))
        .collect();
    if all.is_empty() && is_form {
        all = within(form)
            .filter(|r| states.is_one(*r, &["img"]))
            .collect();
    }
    // The standard notes a name that one element has, and Chrome 159 the first of several as well.
    if let Some(first) = all.first().filter(|r| is_form && past != Some(**r)) {
        note_past_name(interpreter, mem, form, name, *first);
    }
    match all[..] {
        [] => past.map(Value::object),
        [one] => Some(Value::object(one)),
        _ => Some(collection::radios(interpreter, mem, form, name)),
    }
}

/// HTML §4.10.3 The form element, "past names map": under this key a form keeps a map from the names that a script asked it for to the one
/// element that had each.
fn past_names(store: &Store, mem: &Mem, form: Ref<Node>) -> Option<Ref<Map>> {
    let kept = property::kept(store, mem, form, platform::own_name(store, "past names"))?;
    kept.as_handle::<{ tag::STATE }, _>()
}

/// The element that the form had by the name before, unless it is another form's now.
///
/// Residual: an entry is let go of only when the name goes to another element, so that of an element which left the form and came back holds
/// again. The diff that has a removal and a change of `form` tell the form that a control leaves takes it out there; until then a script that
/// takes a renamed control out and puts it back reads it by its first name, where Chrome has undefined.
fn past_name(store: &Store, mem: &Mem, form: Ref<Node>, name: Name) -> Option<Ref<Node>> {
    let entry = Map::get(
        store,
        mem,
        past_names(store, mem, form)?,
        Value::name(name.0),
    )?;
    let r = node::of_value(entry.value);
    let states = States { store, mem };
    let is_within = || states.ancestors(r).any(|above| above == form);
    let is_its = match states.is_one(r, &["img"]) {
        true => is_within(),
        false => states.form(r) == Some(form),
    };
    is_its.then_some(r)
}

fn note_past_name(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    form: Ref<Node>,
    name: Name,
    r: Ref<Node>,
) {
    let store = interpreter.store;
    let all = past_names(store, mem, form).unwrap_or_else(|| {
        let new = Map::new(mem);
        let key = platform::own_name(store, "past names");
        platform::keep(
            interpreter,
            mem,
            form,
            key,
            Value::handle::<{ tag::STATE }, _>(new),
        );
        new
    });
    let (name, r) = (Value::name(name.0), Value::object(r));
    match Map::find(store, mem, all, name) {
        Some(at) => Map::set(mem, all, at, r, Value::HOLE),
        None => _ = Map::add(store, mem, all, name, r, Value::HOLE),
    }
}
