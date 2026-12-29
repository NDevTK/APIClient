//! What a click does: HTML §6.5 Activation behavior of elements, and the activation behavior of a link: HTML §4.6.2 and §4.6.5.

use crate::address::{self, Resolved};
use crate::command;
use crate::control;
use crate::details;
use crate::editing::key_bindings;
use crate::event;
use crate::file_chooser;
use crate::focus;
use crate::frames;
use crate::history;
use crate::javascript;
use crate::member::{Built, steps, web};
use crate::mouse;
use crate::picture_document;
use crate::request::{Aim, Disposition};
use crate::smil;
use crate::state::{self, States};
use crate::window;
use renderer_dom::control::flag;
use renderer_dom::node::{self, Node, flag as node_flag};
use renderer_dom::{Kind, QName, Space, Tree, attributes};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue};
use renderer_js::store::Store;
use renderer_js::text;

pub const ELEMENT: &[Built] = &[steps("click", 2, click)];

/// HTML §6.5 "element.click()".
fn click(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    if s.stage() != 0 {
        s.mem.edit(this).set_flag(node_flag::CLICKED, false);
        return Next::Return(Value::UNDEFINED);
    }
    let event = mouse::click(s.interpreter, s.mem);
    click_on(s, this, event, 1)
}

/// Where a link leads: the `href` of an HTML or SVG `a`, or of an `area`.
pub fn link(store: &Store, mem: &Mem, r: Ref<Node>) -> Option<Value> {
    let of = mem.get(r);
    if !of.is_node() || !of.is_a(Kind::Element) {
        return None;
    }
    let (name, href) = (of.name(), store.name("href"));
    let is = |space, local: &str| name.space() == space && name.local() == store.name(local);
    let own = || attributes::get(mem, r, QName::plain(href));
    if is(Space::Svg, "a") {
        let old = || Some(attributes::linked(store, mem, r)?.1);
        return attributes::animated(store, mem, r, href)
            .or_else(own)
            .or_else(old);
    }
    own().filter(|_| is(Space::Html, "a") || is(Space::Html, "area"))
}

/// What a click on an element does behind its listeners.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Does {
    /// Follows this address.
    Goes(Value),
    /// SVGAElement::DefaultEventHandler: has this animation begin.
    Begins(Ref<Node>),
    /// HTML §4.10.5.1.15 Checkbox state and §4.10.5.1.16 Radio Button state.
    Checks,
    Chooses,
    /// Resets this form, or submits it.
    Resets(Ref<Node>),
    Submits(Ref<Node>),
    /// HTML §4.10.4: clicks this control.
    Labels(Ref<Node>),
    /// HTML §4.10.6: does what its `command` says to this element.
    Commands(Ref<Node>),
    /// HTML §6.12.1: shows or hides a popover.
    Pops,
    /// HTML §4.11.2: opens or closes this details element.
    Unfolds(Ref<Node>),
    /// Opens the picker of a field of a colour or of files.
    Opens,
    /// Shows all of a picture that is a document of its own, or as much as fits the window.
    Zooms,
}

/// The activation behavior of the element for a click whose target is `target`. The standard gives one to every link, button and
/// input, which then may do nothing; Chrome 159 looks for the next one above where nothing is done.
fn does(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>, target: Ref<Node>) -> Option<Does> {
    let store: &Store = interpreter.store;
    if let Some(address) = link(store, mem, r) {
        return Some(match smil::named(store, mem, r, address) {
            Some(animation) => Does::Begins(animation),
            None => Does::Goes(address),
        });
    }
    if !mem.get(r).is_node() || !mem.get(r).is_a(Kind::Element) {
        return None;
    }
    let states = States { store, mem };
    let is_reset = || {
        states.is_input(r, &["reset"])
            || states.is_one(r, &["button"]) && states.button_type(r) == "reset"
    };
    // Whether the click came to one of these below the element.
    let is_below = |is_one: fn(States<'_>, Ref<Node>) -> bool| {
        let path = [target].into_iter().chain(states.ancestors(target));
        let mut path = path.take_while(|of| *of != r);
        path.any(|of| mem.get(of).is_a(Kind::Element) && is_one(states, of))
    };
    if states.is_input(r, &["checkbox"]) {
        Some(Does::Checks)
    } else if states.is_input(r, &["radio"]) {
        Some(Does::Chooses)
    } else if states.is_input(r, &["color"]) && !states.is_disabled(r)
        || file_chooser::has(states, r)
    {
        Some(Does::Opens)
    } else if (is_reset() || states.submits(r)) && states.form(r).is_some() {
        let form = states.form(r).filter(|_| !states.is_disabled(r));
        form.map(if is_reset() {
            Does::Resets
        } else {
            Does::Submits
        })
    } else if let Some(target) = states.commanded(r) {
        Some(Does::Commands(target))
    } else if states.popover_target(r).is_some() {
        Some(Does::Pops)
    } else if states.is_one(r, &["label"]) {
        let control = states.labeled(r).filter(|_| !is_below(is_interactive));
        control.map(Does::Labels)
    } else if picture_document::is_zoomed(interpreter, mem, r) {
        Some(Does::Zooms)
    } else {
        let details = states.folds(r).filter(|_| !is_below(is_control));
        details.map(Does::Unfolds)
    }
}

/// What a click of the person on an element is good for.
pub struct Use {
    /// Whether it follows a link whose address is from outside, or submits a form.
    pub sends: bool,
    /// Whether it does anything by itself, or is a control: a person would click it.
    pub is_used: bool,
}

pub fn use_of(interpreter: &Interpreter<'_>, mem: &Mem, r: Ref<Node>) -> Use {
    let store: &Store = interpreter.store;
    let does = does(interpreter, mem, r, r);
    let sends = match does {
        Some(Does::Goes(address)) => text::has_parts(store, mem, address),
        Some(Does::Submits(_)) => true,
        _ => false,
    };
    let is_used = does.is_some() || is_interactive(States { store, mem }, r);
    Use { sends, is_used }
}

/// HTML §3.2.5.2.7 Interactive content.
fn is_interactive(states: States<'_>, r: Ref<Node>) -> bool {
    const ALWAYS: [&str; 7] = [
        "button", "details", "embed", "iframe", "label", "select", "textarea",
    ];
    states.is_one(r, &ALWAYS)
        || states.is_one(r, &["a"]) && states.has(r, "href")
        || states.is_one(r, &["audio", "video"]) && states.has(r, "controls")
        || states.is_one(r, &["img", "object"]) && states.has(r, "usemap")
        || states.is_one(r, &["input"]) && states.input_type(r) != "hidden"
}

/// What of a summary takes a click for itself: in Chrome 159 a control or its label, whether it does anything with it or not.
fn is_control(states: States<'_>, r: Ref<Node>) -> bool {
    const NAMES: [&str; 9] = [
        "button", "fieldset", "input", "label", "object", "output", "select", "summary", "textarea",
    ];
    states.is_one(r, &NAMES)
}

/// Whether the element has an activation behavior for an event whose target is `target`: a link alone for the button in the middle, by
/// which Chrome 159 opens it in a tab (HTMLAnchorElement's IsLinkClick).
pub fn is_active(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    event: Ref<Object>,
    (r, target): (Ref<Node>, Ref<Node>),
) -> bool {
    match button(interpreter.store, mem, event) {
        Some(0) => does(interpreter, mem, r, target).is_some(),
        Some(_) => matches!(does(interpreter, mem, r, target), Some(Does::Goes(_))),
        None => false,
    }
}

/// The button by which the event asks for the activation behavior of its target: DOM §2.9 "dispatch", its "isActivationEvent". Chrome 159
/// lets the main button alone act, and the one in the middle by `auxclick`.
pub fn button(store: &Store, mem: &Mem, r: Ref<Object>) -> Option<i32> {
    let kind = mem.get(event::of(mem, r)).kind;
    let is = |name| kind == Value::name(store.name(name).0);
    let wanted = match (is("click"), is("auxclick")) {
        (true, _) => 0,
        (_, true) => 1,
        _ => return None,
    };
    let is_it = crate::platform::implements(store, mem, r, Home::MouseEvent)
        && event::member(mem, r, Home::MouseEvent, "button") == Value::int(wanted);
    is_it.then_some(wanted)
}

/// What `before` found: that a box was checked and that it was neither, and that it was a radio button.
mod was {
    pub const ON: i32 = 1;
    pub const INDETERMINATE: i32 = 2;
    pub const RADIO: i32 = 4;
}

/// The "legacy-pre-activation behavior", which comes before the listeners: a box and a radio button are what the click makes them.
/// What was there: a number, the radio button that was the checked one, or a hole for an element that has no such behavior.
pub fn before(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Value {
    let store: &Store = interpreter.store;
    let states = States { store, mem };
    match does(interpreter, mem, r, r) {
        Some(Does::Checks) => {
            let held = node::control(mem, r);
            let is_neither = held.is_some_and(|held| held.has(flag::INDETERMINATE));
            let was_on = states.is_checked(r);
            let found =
                (i32::from(was_on) * was::ON) | (i32::from(is_neither) * was::INDETERMINATE);
            control::check(store, mem, r, !was_on, true);
            node::control_mut(mem, r).set(flag::INDETERMINATE, false);
            Value::int(found)
        }
        Some(Does::Chooses) => {
            let was_on = states.is_checked(r);
            let mut others = states.group(r).into_iter();
            let other = others.find(|of| *of != r && states.is_checked(*of));
            control::check(store, mem, r, true, true);
            let found = was::RADIO | (i32::from(was_on) * was::ON);
            other.map_or(Value::int(found), Value::object)
        }
        _ => Value::HOLE,
    }
}

/// The "legacy-canceled-activation behavior": the box or the radio button is again what it was, as `before` found it.
pub fn undo(interpreter: &Interpreter<'_>, mem: &mut Mem, r: Ref<Node>, found: Value) {
    let store: &Store = interpreter.store;
    let states = States { store, mem };
    if let Some(other) = found.as_object() {
        // One that left the group takes nothing from this one.
        if states.is_input(other, &["radio"]) {
            control::check(store, mem, other, true, true);
        }
    } else if let Some(found) = found.as_int() {
        control::check(store, mem, r, found & was::ON != 0, true);
        if found & was::INDETERMINATE != 0 {
            node::control_mut(mem, r).set(flag::INDETERMINATE, true);
        }
    }
}

/// The activation behavior of the element in `A`, given the event in `B`, what `before` found in `C` and the event's target in `D`.
pub fn activate(s: &mut Step<'_, '_>) -> Next {
    let store: &Store = s.interpreter.store;
    let (this, event, target) = (s.object(A), s.object(B), s.object(D));
    if s.stage() == 0 && s.at(C) != Value::HOLE {
        return checked(s, this);
    }
    match s.stage() {
        // The listeners may have made something else of the element.
        0 => match does(s.interpreter, s.mem, this, target) {
            Some(Does::Goes(href)) if text::has_parts(store, s.mem, href) => {
                history::tell_host(s, "href", href, OWN, 1)
            }
            Some(Does::Goes(_)) => s.to(1),
            Some(Does::Begins(animation)) => {
                smil::begins_by_link(s.interpreter, s.mem, animation);
                Next::Return(Value::UNDEFINED)
            }
            Some(Does::Resets(form)) => s.run_last(web(store).reset, [Value::object(form)]),
            Some(Does::Submits(form)) => {
                let given = [Value::object(form), Value::object(this), Value::TRUE];
                s.run_last(web(store).submit, given)
            }
            // Chrome 159 gives the control the focus, whoever clicked the label.
            Some(Does::Labels(control)) => {
                if !need!(focus::is_focusable(s, control)) {
                    return s.to(FOLLOWS);
                }
                let is_seen = focus::is_always_seen(States { store, mem: s.mem }, control);
                let flags = Value::int(if is_seen { 0 } else { focus::UNSEEN });
                s.run(
                    web(store).refocus,
                    [Value::object(control), flags],
                    OWN,
                    FOLLOWS,
                )
            }
            // ColorInputType::HandleDOMActivateEvent.
            Some(Does::Opens) => {
                if !window::is_active(s.interpreter, s.mem) {
                    return Next::Return(Value::UNDEFINED);
                }
                window::is_used(s.interpreter, s.mem);
                if file_chooser::has(States { store, mem: s.mem }, this) {
                    file_chooser::opens(s.interpreter, s.mem, this);
                    return Next::Return(Value::UNDEFINED);
                }
                s.run_last(web(store).picker_opens, [Value::object(this)])
            }
            Some(Does::Zooms) => s.run_last(
                web(store).zooms,
                [Value::object(this), Value::object(event)],
            ),
            Some(Does::Commands(target)) => {
                let given = [Value::object(this), Value::object(target)];
                s.run_last(web(store).raised.command, given)
            }
            Some(Does::Pops) => command::pops(s, this, target),
            Some(Does::Unfolds(details)) => {
                let is_open = details::is_open(s.interpreter, s.mem, details);
                details::set_open(s.interpreter, s.mem, details, !is_open);
                Next::Return(Value::UNDEFINED)
            }
            Some(Does::Checks | Does::Chooses) | None => Next::Return(Value::UNDEFINED),
        },
        1 => go(s, this, event),
        FOLLOWS => {
            let Some(Does::Labels(control)) = does(s.interpreter, s.mem, this, target) else {
                return Next::Return(Value::UNDEFINED);
            };
            let click = mouse::click(s.interpreter, s.mem);
            mouse::follow(s.interpreter.store, s.mem, click, event);
            click_on(s, control, click, CLICKED)
        }
        // `input` was fired, and `change` comes behind it.
        2 => tell(s, this, "change", 0, 3),
        CLICKED => {
            let control = s.object(OWN + 1);
            s.mem.edit(control).set_flag(node_flag::CLICKED, false);
            Next::Return(Value::UNDEFINED)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// The stage of `activate` behind the click on a label's control.
const CLICKED: i32 = 4;
/// Its stage in front of that click.
const FOLLOWS: i32 = 5;

/// Fires the events for a box or a radio button that a click changed.
fn checked(s: &mut Step<'_, '_>, this: Ref<Node>) -> Next {
    let store: &Store = s.interpreter.store;
    let states = States { store, mem: s.mem };
    let is_one = states.is_input(this, &["checkbox", "radio"]);
    // Chrome 159 compares with what a radio button was before, and does not for a box.
    let was_on = s.at(C).as_int().is_some_and(|found| found & was::ON != 0);
    let is_radio = states.is_input(this, &["radio"]);
    let is_same = is_radio && states.is_checked(this) == was_on;
    if !is_one || is_same || !crate::tree::is_connected(s.mem, this) {
        return Next::Return(Value::UNDEFINED);
    }
    tell(s, this, "input", event::flag::COMPOSED, 2)
}

fn tell(s: &mut Step<'_, '_>, at: Ref<Node>, kind: &str, flags: u16, then: i32) -> Next {
    let flags = event::flag::BUBBLES | flags;
    let event = event::create(s.interpreter, s.mem, Home::Event, kind, flags, &[]);
    let given = [Value::object(event), Value::object(at), Value::int(0)];
    s.run(web(s.interpreter.store).dispatch, given, OWN, then)
}

/// Clicks an element with this event, unless it is disabled or is being clicked: `then` lowers the flag of the element, which stands
/// in the cell behind `OWN`.
fn click_on(s: &mut Step<'_, '_>, r: Ref<Node>, event: Ref<Object>, then: i32) -> Next {
    let is_off = state::is_disabled_control(s.interpreter.store, s.mem, r);
    if is_off || s.mem.get(r).has(node_flag::CLICKED) {
        return Next::Return(Value::UNDEFINED);
    }
    s.mem.edit(r).set_flag(node_flag::CLICKED, true);
    s.set(OWN + 1, Value::object(r));
    let dispatch = web(s.interpreter.store).dispatch;
    let given = [Value::object(event), Value::object(r), Value::int(0)];
    s.run(dispatch, given, OWN, then)
}

/// Follows the link.
///
/// Residual: `ping`, whose addresses are told of the click, and an address that is none, for which Chrome 159 leaves the page.
fn go(s: &mut Step<'_, '_>, this: Ref<Node>, event: Ref<Object>) -> Next {
    let store: &Store = s.interpreter.store;
    let member = |name| event::member(s.mem, event, Home::MouseEvent, name);
    let keys = ["ctrlKey", "metaKey", "shiftKey", "altKey"].map(|key| member(key) == Value::TRUE);
    let [control, meta, shift, alt] = keys;
    let is_middle = button(store, s.mem, event) == Some(1);
    let is_tab = key_bindings::opens_beside(control, meta) || is_middle;
    // Blink's NavigationPolicyFromEventModifiers.
    let stands = match (is_tab, shift) {
        (true, true) => Some(Disposition::Front),
        (true, false) => Some(Disposition::Behind),
        (false, true) => Some(Disposition::Window),
        (false, false) => None,
    };
    let Some(href) = link(store, s.mem, this) else {
        return Next::Return(Value::UNDEFINED);
    };
    // §4.6.5 "cannot navigate".
    let (document, name) = (
        window::document(s.interpreter, s.mem),
        s.mem.get(this).name(),
    );
    let is_free = name == QName::html(store.name("a")) || crate::tree::is_connected(s.mem, this);
    if s.mem.get(this).owner() != document || !is_free {
        return Next::Return(Value::UNDEFINED);
    }
    let Resolved::Is(to) = address::resolve(s.interpreter, s.mem, document, href) else {
        return Next::Return(Value::UNDEFINED);
    };
    let mut aim = aim_of(s, this, None);
    if alt && javascript::is_one(s.interpreter, s.mem, to) {
        // As in Chrome 159, with Ctrl too: such an address is no file, and runs.
    } else if let Some(stands) = stands {
        (aim.window, aim.is_alone) = ("_blank".to_owned(), true);
        aim.stands = stands;
    } else if alt {
        aim.download.get_or_insert_default();
    }
    let is_persons = event::flags(s.mem, event) & event::flag::TRUSTED != 0;
    aim.is_of_link = is_persons;
    history::follow(s, to, aim, (Value::object(this), is_persons))
}

/// What a link, an area or a form says of its navigation, with the target that a button gave it: §4.2.3 "get an element's target", §7.3.1.7 "choose a navigable",
/// §4.6.5 "get an element's noopener", §4.6.7.13 and §4.6.7.14, the link types `noopener` and `noreferrer`.
pub fn aim_of(s: &Step<'_, '_>, r: Ref<Node>, target: Option<String>) -> Aim {
    let store: &Store = s.interpreter.store;
    let get = |r, name| {
        let v = attributes::get(s.mem, r, QName::plain(store.name(name)))?;
        Some(text::whole(store, s.mem, v).to_string())
    };
    let base = || address::target_of(store, s.mem, s.mem.get(r).owner());
    let base = || base().map(|v| text::whole(store, s.mem, v).to_string());
    let own = || get(r, "target");
    let mut window = target.or_else(own).or_else(base).unwrap_or_default();
    // A name that a line break and `<` stand in is one that ran out of its quotes.
    let is_dangling = window.contains(['\n', '\t']) && window.contains('<');
    let lowered = window.to_ascii_lowercase();
    if is_dangling || lowered == "_blank" {
        "_blank".clone_into(&mut window);
    } else if lowered == "_self"
        || frames::is_outermost(s.interpreter, s.mem) && ["_parent", "_top"].contains(&&lowered[..])
        || window == window::target_name(s.interpreter, s.mem)
    {
        window.clear();
    }
    let rel = get(r, "rel").unwrap_or_default().to_ascii_lowercase();
    let has = |word: &str| rel.split_ascii_whitespace().any(|of| of == word);
    let policy = match has("noreferrer") {
        true => "no-referrer".to_owned(),
        false => get(r, "referrerpolicy").unwrap_or_default(),
    };
    Aim {
        replaces: false,
        is_alone: has("noopener") || has("noreferrer") || window == "_blank" && !has("opener"),
        stands: Disposition::Front,
        popup: None,
        window,
        policy,
        download: get(r, "download"),
        other: 0,
        is_of_form: false,
        is_of_link: false,
        sandbox: None,
    }
}
