//! What a button does to an element that it names: HTML §4.10.6 The button element, its `command`, and §6.12.1 The popover target
//! attributes; and what a press of the pointer does to what it was not on: §6.12.2 Popover light dismiss and §4.11.5 Dialog light dismiss.

use crate::dialog;
use crate::element;
use crate::event;
use crate::member::{Built, attribute, web};
use crate::popover::{self, Sort};
use crate::state::States;
use crate::tree::is_connected;
use crate::view;
use crate::window;
use renderer_dom::node::{self, Node};
use renderer_dom::raised::{self, DIALOG, POPOVER, flag};
use renderer_dom::shadow;
use renderer_dom::{QName, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::machine::{A, B, C, D, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::ObjectValue;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// The keywords of `command`.
const COMMANDS: [&str; 6] = [
    "toggle-popover",
    "show-popover",
    "hide-popover",
    "close",
    "request-close",
    "show-modal",
];

pub const BUTTON: &[Built] = &[attribute(
    "command",
    |call| {
        let states = States {
            store: call.interpreter.store,
            mem: call.mem,
        };
        let r = call.this.as_object().expect("checked by who calls");
        Ok(Value::name(call.store().name(&states.command(r)).0))
    },
    |call| {
        let r = call.this.as_object().expect("checked by who calls");
        let (name, value) = (QName::plain(call.store().name("command")), call.argument(0));
        element::change(call, r, name, Some(value));
        Ok(Value::UNDEFINED)
    },
)];

impl States<'_> {
    /// The state of `command`: its keyword, a "custom command keyword" as it is, or nothing for "unknown".
    fn command(self, r: Ref<Node>) -> String {
        if let Some(own) = self.text(r, "command").filter(|own| own.starts_with("--")) {
            return own;
        }
        let word = self.keyword(r, "command");
        if COMMANDS.contains(&&word[..]) {
            word
        } else {
            String::new()
        }
    }

    /// §2.6.1 "get the attr-associated element": the one that a script gave for the attribute, or the first with the `id` it says.
    pub fn associated(self, r: Ref<Node>, name: &str) -> Option<Ref<Node>> {
        if let Some(given) = node::named(self.mem, r, self.store.name(name)) {
            return shadow::includes(self.mem, self.root(given), r).then_some(given);
        }
        let id = text::whole(self.store, self.mem, self.value(r, name)?);
        self.by_id(self.root(r), &id).filter(|_| !id.is_empty())
    }

    /// The buttons of §6.12.1: a button element, and an input that is one.
    fn is_a_button(self, r: Ref<Node>) -> bool {
        self.is_one(r, &["button"]) || self.is_input(r, &["submit", "button", "reset", "image"])
    }

    /// The element that a click on the button commands, where nothing of its form comes first.
    pub fn commanded(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let is_free = self.is_one(r, &["button"]) && !self.is_disabled(r) && !self.is_of_form(r);
        self.associated(r, "commandfor").filter(|_| is_free)
    }

    /// Whether what a click on the button does is its form's, or nothing for one that is of a form and says no `type`.
    fn is_of_form(self, r: Ref<Node>) -> bool {
        const PLAIN: [&str; 1] = ["button"];
        let is_plain = match self.is_one(r, &["button"]) {
            true => PLAIN.contains(&&self.keyword(r, "type")[..]),
            false => self.is_input(r, &PLAIN),
        };
        !is_plain && self.form(r).is_some()
    }

    /// "Popover target element".
    pub fn popover_target(self, r: Ref<Node>) -> Option<Ref<Node>> {
        if !self.is_a_button(r) || self.is_disabled(r) || self.is_of_form(r) {
            return None;
        }
        let found = self.associated(r, "popovertarget")?;
        popover::sort_of(self.store, self.mem, found).map(|_| found)
    }

    /// "Get the target popover".
    fn target_popover(self, r: Ref<Node>) -> Option<Ref<Node>> {
        if !self.is_one(r, &["button"]) {
            return self.popover_target(r);
        }
        if self.is_disabled(r) || self.associated(r, "commandfor").is_none() {
            return self.popover_target(r);
        }
        let target = self.commanded(r)?;
        let is_one = self.command(r).ends_with("-popover");
        let sort = popover::sort_of(self.store, self.mem, target);
        sort.filter(|_| is_one).map(|_| target)
    }
}

/// What the click on the button in `A` does to the element in `B` by its `command`.
pub fn command(s: &mut Step<'_, '_>) -> Next {
    let (button, target) = (s.object(A), s.object(B));
    let store: &Store = s.interpreter.store;
    if s.stage() == 0 {
        let states = States { store, mem: s.mem };
        let command = states.command(button);
        // "Is valid command", by the name of the element.
        let is_valid = match &command[..] {
            "" => false,
            of if of.starts_with("--") => true,
            _ if !s.mem.get(target).name().is_html() => false,
            of if of.ends_with("-popover") => true,
            _ => dialog::is_dialog(s.mem, target),
        };
        if !is_valid {
            return Next::Return(Value::UNDEFINED);
        }
        let command = Value::name(store.name(&command).0);
        s.set(C, command);
        let given = [("source", s.at(A)), ("command", command)];
        let (home, flags) = (Home::CommandEvent, event::flag::CANCELABLE);
        let new = event::create(s.interpreter, s.mem, home, "command", flags, &given);
        let given = [Value::object(new), s.at(B), Value::int(0)];
        return s.run(web(store).dispatch, given, OWN, 1);
    }
    if s.at(OWN) == Value::FALSE || !is_connected(s.mem, target) {
        return Next::Return(Value::UNDEFINED);
    }
    let command = Name(s.at(C).as_name().expect("a command"));
    let command = store.text(command).to_string();
    let machines = web(store).raised;
    let shows = raised::has(s.mem, target, flag::SHOWS);
    let is_open = dialog::is_open(s.interpreter, s.mem, target);
    let states = States { store, mem: s.mem };
    let value = states.value(button, "value").unwrap_or(Value::HOLE);
    match &command[..] {
        "show-popover" | "hide-popover" | "toggle-popover" => {
            let hides = command == "hide-popover" || command == "toggle-popover" && shows;
            toggle_popover(s, target, button, hides)
        }
        "close" | "request-close" if is_open && !shows => {
            let machine = match &command[..] {
                "close" => machines.close_dialog,
                _ => machines.request_close,
            };
            s.run_last(machine, [s.at(B), value, s.at(A)])
        }
        "show-modal" if !is_open && !shows => {
            let given = [s.at(B), Value::TRUE, s.at(A), Value::HOLE];
            s.run_last(machines.open_dialog, given)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// Shows the popover for the button, or hides it, where that may be.
fn toggle_popover(
    s: &mut Step<'_, '_>,
    popover: Ref<Node>,
    button: Ref<Node>,
    hides: bool,
) -> Next {
    if !popover::is_valid(s, popover, hides) {
        return Next::Return(Value::UNDEFINED);
    }
    let machines = web(s.interpreter.store).raised;
    let (popover, button) = (Value::object(popover), Value::object(button));
    if hides {
        let how = Value::int(popover::FOCUSES | popover::FIRES);
        return s.run_last(machines.hide_popover, [popover, how, button, Value::NULL]);
    }
    s.run_last(machines.show_popover, [popover, Value::NULL, button])
}

/// "Popover target attribute activation behavior" of the button, for a click whose target is `target`.
pub fn pops(s: &mut Step<'_, '_>, button: Ref<Node>, target: Ref<Node>) -> Next {
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    let Some(popover) = states.popover_target(button) else {
        return Next::Return(Value::UNDEFINED);
    };
    let is_within = shadow::includes(s.mem, popover, target)
        && popover != button
        && shadow::includes(s.mem, button, popover);
    let shows = raised::has(s.mem, popover, flag::SHOWS);
    let action = states.keyword(button, "popovertargetaction");
    if is_within || action == "show" && shows || action == "hide" && !shows {
        return Next::Return(Value::UNDEFINED);
    }
    toggle_popover(s, popover, button, shows)
}

/// "Topmost clicked popover".
fn clicked(store: &Store, mem: &Mem, at: Ref<Node>) -> Option<Ref<Node>> {
    let states = States { store, mem };
    let document = mem.get(at).owner();
    let mut all = raised::popovers(mem, document, flag::AUTO);
    all.extend(raised::popovers(mem, document, flag::HINT));
    let place = |r: Option<Ref<Node>>| all.iter().position(|of| Some(*of) == r);
    let above = |r: &Ref<Node>| shadow::flat_parent(store, mem, *r);
    let path =
        || std::iter::successors(Some(at), above).filter(|r| mem.get(*r).is_a(node::Kind::Element));
    let own = path().find(|r| all.contains(r));
    let target = path().find_map(|r| {
        let of = states.target_popover(r)?;
        let is_light = popover::sort_of(store, mem, of).is_some_and(|sort| sort != Sort::Manual);
        (is_light && raised::has(mem, of, flag::SHOWS)).then_some(of)
    });
    if place(own) > place(target) {
        own
    } else {
        target
    }
}

/// "Run light dismiss activities" for a press of the pointer, or for a release where `B` is false, on the node in `A`. `C` and `D`: where in
/// the window.
pub fn light_dismiss(s: &mut Step<'_, '_>) -> Next {
    let (at, is_press) = (s.object(A), s.at(B) == Value::TRUE);
    let document = s.mem.get(at).owner();
    let store: &Store = s.interpreter.store;
    if raised::layers(s.mem, document).is_none()
        || document != window::document(s.interpreter, s.mem)
    {
        return Next::Return(Value::UNDEFINED);
    }
    let same = |s: &mut Step<'_, '_>, place: usize, found: Option<Ref<Node>>| {
        let found = found.unwrap_or(Ref::NONE);
        let pressed = &mut raised::edit_layers(s.mem, document).pressed[place];
        let is_same = *pressed == found;
        *pressed = if is_press { found } else { Ref::NONE };
        is_same && !is_press
    };
    if s.stage() == 0 {
        let is_any = [flag::AUTO, flag::HINT]
            .iter()
            .any(|mode| !raised::popovers(s.mem, document, *mode).is_empty());
        let found = clicked(store, s.mem, at);
        if !is_any || !same(s, POPOVER, found) {
            return s.to(1);
        }
        let given = [
            found.map_or(Value::HOLE, Value::object),
            Value::int(popover::FIRES),
            Value::object(document),
        ];
        return s.run(web(store).raised.hide_until, given, OWN, 1);
    }
    let Some(last) = raised::dialogs(s.mem, document).last().copied() else {
        return Next::Return(Value::UNDEFINED);
    };
    let is_outside = if dialog::is_dialog(s.mem, at) {
        let point = [C, D].map(|cell| s.number(cell));
        !need!(view::is_within(s, at, point))
    } else {
        false
    };
    let found = dialog::clicked(s.interpreter, s.mem, at, is_outside);
    let states = States { store, mem: s.mem };
    let is_any = states.closed_by(last) == "any";
    if !same(s, DIALOG, found) || found == Some(last) || !is_any {
        return Next::Return(Value::UNDEFINED);
    }
    let watcher = raised::of(s.mem, last).and_then(|of| of.watchers[DIALOG].some());
    let watcher = watcher.expect("a dialog of the list has its watcher");
    let given = [raised::watcher_value(watcher), Value::FALSE];
    s.run_last(web(store).raised.asks_watcher, given)
}
