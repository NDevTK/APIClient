//! What a key writes in a field, and where it leaves the caret: Input Events 2 §4.1.2 "inputType values" for `input` and `textarea`.

use crate::control::{self, place};
use crate::event;
use crate::focus;
use crate::state::States;
use crate::visit::Keys;
use renderer_dom::Tree;
use renderer_dom::control::flag;
use renderer_dom::focus as kept;
use renderer_dom::node::{self, Changes, Node};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::machine::Step;
use renderer_js::object::ObjectValue;
use renderer_js::realm::Intrinsic;
use renderer_js::store::Store;
use renderer_js::text;

/// A part of a field's units that others take the place of.
pub struct Write {
    kind: &'static str,
    /// `data`, for a text.
    data: Option<String>,
    from: usize,
    to: usize,
    new: Vec<u16>,
}

/// Whether the person writes in the element.
fn is_field(states: States<'_>, r: Ref<Node>) -> bool {
    const DATES: [&str; 5] = ["date", "datetime-local", "month", "time", "week"];
    let is_one = states.is_one(r, &["textarea"])
        || states.is_one(r, &["input"]) && !states.is_input(r, &DATES);
    is_one && focus::takes_text(states, r)
}

fn is_open(states: States<'_>, r: Ref<Node>) -> bool {
    is_field(states, r) && !states.has(r, "readonly") && !states.is_disabled(r)
}

fn is_low(unit: u16) -> bool {
    (0xDC00..0xE000).contains(&unit)
}

/// The place of the character before or behind one, which may have two units.
fn beside(units: &[u16], at: usize, is_on: bool) -> usize {
    if is_on {
        let next = (at + 1).min(units.len());
        let is_half = units.get(next).is_some_and(|unit| is_low(*unit)) && at < next;
        return if is_half && !is_low(units[at]) {
            next + 1
        } else {
            next
        };
    }
    let last = at.saturating_sub(1);
    match units.get(last).is_some_and(|unit| is_low(*unit)) && last > 0 {
        true => last - 1,
        false => last,
    }
}

/// The end of the word before or behind a place.
fn word(units: &[u16], at: usize, is_on: bool) -> usize {
    let is_part = |at: usize| {
        let c = char::from_u32(units[at].into());
        c.is_none_or(|c| c.is_alphanumeric() || c == '_')
    };
    let mut at = at;
    let is_in = |at: usize| if is_on { at < units.len() } else { at > 0 };
    let own = |at: usize| if is_on { at } else { at - 1 };
    for part in [false, true] {
        while is_in(at) && is_part(own(at)) == part {
            at = if is_on { at + 1 } else { at - 1 };
        }
    }
    at
}

/// What the key writes in the element, or none for one that writes nothing there.
pub fn write_of(
    states: States<'_>,
    r: Ref<Node>,
    key: &str,
    text: &str,
    keys: Keys,
) -> Option<Write> {
    if !is_open(states, r) || keys.meta || keys.alt {
        return None;
    }
    let units = states.written_in(r);
    let (from, to) = states.chosen(r, units.len() as u32);
    let (from, to) = (from as usize, to as usize);
    let is_word = keys.control;
    let gone = |kinds: [&'static str; 2], is_on: bool| {
        let end = match (from == to, is_word) {
            (false, _) => to,
            (true, false) => beside(&units, from, is_on),
            (true, true) => word(&units, from, is_on),
        };
        Write {
            kind: kinds[usize::from(is_word && from == to)],
            data: None,
            from: from.min(end),
            to: to.max(end),
            new: Vec::new(),
        }
    };
    match key {
        "Backspace" => return Some(gone(["deleteContentBackward", "deleteWordBackward"], false)),
        "Delete" => return Some(gone(["deleteContentForward", "deleteWordForward"], true)),
        _ if text.is_empty() || keys.control => return None,
        _ => {}
    }
    if text == "\r" {
        return Some(Write {
            kind: "insertLineBreak",
            data: None,
            from,
            to,
            new: vec![u16::from(b'\n')],
        });
    }
    let is_number = states.is_input(r, &["number"]);
    if is_number && !text.chars().all(|c| "+-.0123456789Ee".contains(c)) {
        return None;
    }
    let mut new: Vec<u16> = text.encode_utf16().collect();
    // HTML §4.10.5.3.1 The maxlength and minlength attributes.
    let most = states.text(r, "maxlength").filter(|_| !is_number);
    if let Some(most) = most.and_then(|most| most.trim().parse::<usize>().ok()) {
        new.truncate(most.saturating_sub(units.len() - (to - from)));
    }
    Some(Write {
        kind: "insertText",
        data: Some(text.to_owned()),
        from,
        to,
        new,
    })
}

impl Write {
    pub fn is_line(&self) -> bool {
        self.kind == "insertLineBreak"
    }

    pub fn event(&self, s: &mut Step<'_, '_>, kind: &str, flags: u16) -> Value {
        let store: &Store = s.interpreter.store;
        let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
        let data = self.data.as_ref();
        let data = data.map_or(Value::NULL, |data| Value::name(store.name(data).0));
        let given = [
            ("view", Value::object(global)),
            ("inputType", Value::name(store.name(self.kind).0)),
            ("data", data),
        ];
        let flags = flags | event::flag::BUBBLES | event::flag::COMPOSED;
        let home = Home::InputEvent;
        Value::object(event::create(
            s.interpreter,
            s.mem,
            home,
            kind,
            flags,
            &given,
        ))
    }

    /// Writes it. Whether it changes anything.
    pub fn goes_into(&self, store: &Store, mem: &mut Mem, r: Ref<Node>) -> bool {
        if self.from == self.to && self.new.is_empty() {
            return false;
        }
        let page = mem.get(r).owner();
        let before = control::value(store, mem, r);
        kept::note_before(mem, page, Some(before));
        let mut units = States { store, mem }.written_in(r);
        units.splice(self.from..self.to, self.new.iter().copied());
        let value = text::of_units(mem, &units);
        control::set_value(mem, r, value);
        let at = (self.from + self.new.len()) as u32;
        place(mem, r, Some((at, at)));
        true
    }
}

/// Whether the field has another value than before the person typed into it: HTML §4.10.5.5 "commit".
pub fn is_changed(store: &Store, mem: &mut Mem, page: Ref<Node>, r: Ref<Node>) -> bool {
    let Some(before) = kept::before(mem, page) else {
        return false;
    };
    let now = control::value(store, mem, r);
    text::whole(store, mem, now) != text::whole(store, mem, before)
}

/// Has the key move the caret of the field, or the end of its selection with Shift. Whether it is one that does so.
pub fn moves(store: &Store, mem: &mut Mem, r: Ref<Node>, key: &str, keys: Keys) -> bool {
    let states = States { store, mem };
    if !is_field(states, r) || keys.alt {
        return false;
    }
    let units = states.written_in(r);
    let length = units.len();
    let (from, to) = states.chosen(r, length as u32);
    let (from, to) = (from as usize, to as usize);
    if key.eq_ignore_ascii_case("a") && (keys.control || keys.meta) {
        place(mem, r, Some((0, length as u32)));
        return true;
    }
    let is_back = node::control(mem, r).is_some_and(|held| held.has(flag::BACKWARD));
    let (stays, goes) = if is_back { (to, from) } else { (from, to) };
    const LINE: u16 = b'\n' as u16;
    let line = |at: usize| units[..at].iter().rposition(|unit| *unit == LINE);
    let start = |at: usize| line(at).map_or(0, |at| at + 1);
    let end = |at: usize| {
        let rest = units[at..].iter().position(|unit| *unit == LINE);
        rest.map_or(length, |more| at + more)
    };
    let is_open = from != to && !keys.shift;
    let now = match key {
        "ArrowLeft" if is_open => from,
        "ArrowRight" if is_open => to,
        "ArrowLeft" | "ArrowRight" => {
            let is_on = key == "ArrowRight";
            let step = if keys.control { word } else { beside };
            step(&units, goes, is_on)
        }
        "Home" if keys.control => 0,
        "End" if keys.control => length,
        "Home" => start(goes),
        "End" => end(goes),
        // Residual: the lines are those of the text and not those that its box breaks it into. The next diff has the field's own boxes.
        // It shows as a caret that jumps over a long paragraph.
        "ArrowUp" => match line(goes) {
            None => 0,
            Some(last) => (start(last) + goes - start(goes)).min(last),
        },
        "ArrowDown" => match end(goes) {
            at if at == length => length,
            at => (at + 1 + goes - start(goes)).min(end(at + 1)),
        },
        _ => return false,
    };
    let anchor = if keys.shift { stays } else { now };
    Changes::note(mem, r);
    let at = (anchor.min(now) as u32, anchor.max(now) as u32);
    place(mem, r, Some(at));
    if anchor != now {
        let way = if now < anchor {
            flag::BACKWARD
        } else {
            flag::FORWARD
        };
        node::control_mut(mem, r).set(way, true);
    }
    true
}
