//! What a key writes in a field, and where it leaves the caret: Input Events 2 §4.1.2 "inputType values" for `input` and `textarea`.

use crate::control;
use crate::editing::composition;
use crate::editing::edits::{self, Kind};
use crate::editing::frame_selection;
use crate::event;
use crate::member::web;
use crate::number_input;
use crate::picker::suggestions;
use crate::state::States;
use crate::target::OUTSIDE;
use crate::tasks;
use crate::visit::Keys;
use renderer_dom::Tree;
use renderer_dom::focus as kept;
use renderer_dom::node::Node;
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::realm::Intrinsic;
use renderer_js::store::Store;
use renderer_js::text;

const COMPOSES: &str = "insertCompositionText";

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
pub fn is_open(states: States<'_>, r: Ref<Node>) -> bool {
    frame_selection::takes(states, r) && !states.has(r, "readonly") && !states.is_disabled(r)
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

/// HTML §4.10.5.3.1 The maxlength and minlength attributes: what is written goes no further than there is room beside what stays.
fn shorten(states: States<'_>, r: Ref<Node>, stays: usize, new: &mut Vec<u16>) {
    let most = states
        .text(r, "maxlength")
        .filter(|_| !states.is_input(r, &["number"]));
    if let Some(most) = most.and_then(|most| most.trim().parse::<usize>().ok()) {
        new.truncate(most.saturating_sub(stays));
    }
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
    // Residual. Not covered: a line that the field's width breaks, whose part before it goes too. The next diff builds: the lines of
    // `layout/fields.rs` asked here. Absence shows as: more than a line gone by Ctrl+Shift+Backspace in a textarea.
    let is_line = keys.control && keys.shift;
    let gone = |kinds: [&'static str; 2], is_on: bool| {
        let end = match (from == to, is_word) {
            (false, _) => to,
            (true, _) if is_line => {
                let start = units[..from].iter().rposition(|unit| *unit == 0x0A);
                start.map_or(0, |start| start + 1)
            }
            (true, false) => beside(&units, from, is_on),
            (true, true) => word(&units, from, is_on),
        };
        Write {
            kind: match from == to {
                true if is_line => "deleteSoftLineBackward",
                true if is_word => kinds[1],
                _ => kinds[0],
            },
            data: None,
            from: from.min(end),
            to: to.max(end),
            new: Vec::new(),
        }
    };
    match key {
        "Delete" if is_line => return None,
        "Backspace" => {
            return Some(gone(["deleteContentBackward", "deleteWordBackward"], false));
        }
        "Delete" => {
            return Some(gone(["deleteContentForward", "deleteWordForward"], true));
        }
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
    let new = taken(states, r, text, (&units, [from, to]));
    Some(Write {
        kind: "insertText",
        data: Some(text.to_owned()),
        from,
        to,
        new,
    })
}

/// What of a text a field takes in the place of these of its units. One that is a line has spaces for line feeds.
fn taken(
    states: States<'_>,
    r: Ref<Node>,
    given: &str,
    (units, [from, to]): (&[u16], [usize; 2]),
) -> Vec<u16> {
    let is_line = !states.is_one(r, &["textarea"]);
    let text = match states.is_input(r, &["number"]) {
        true => {
            let [left, right] = [&units[..from], &units[to..]].map(String::from_utf16_lossy);
            number_input::taken(&left, &right, given)
        }
        false if is_line => given.replace('\n', " "),
        false => given.to_owned(),
    };
    let mut new: Vec<u16> = text.encode_utf16().collect();
    shorten(states, r, units.len() - (to - from), &mut new);
    new
}

impl Write {
    /// What a command does by a script. Its text is told of as the field took it.
    pub fn by_command(states: States<'_>, r: Ref<Node>, kind: Kind, given: &str) -> Write {
        let key = match kind {
            Kind::DeleteBack => "Backspace",
            Kind::DeleteOn => "Delete",
            _ => "",
        };
        if !key.is_empty() {
            let write = write_of(states, r, key, "", Keys::default());
            return write.expect("the field is open");
        }
        let units = states.written_in(r);
        let (from, to) = states.chosen(r, units.len() as u32);
        let (from, to) = (from as usize, to as usize);
        let has_lines = states.is_one(r, &["textarea"]);
        let of = |kind, data, new| Write {
            kind,
            data,
            from,
            to,
            new,
        };
        match kind {
            Kind::InsertParagraph => of("insertParagraph", None, vec![0x0A]),
            Kind::InsertLineBreak => of("insertLineBreak", None, vec![0x0A]),
            _ => {
                let new = taken(states, r, given, (&units, [from, to]));
                let data = String::from_utf16_lossy(&new);
                match kind {
                    Kind::InsertHtml if has_lines => of("", None, new),
                    _ if has_lines && given == "\n" => of("insertText", None, new),
                    _ => of("insertText", Some(data), new),
                }
            }
        }
    }

    /// What is selected in the field goes to the clipboard.
    pub fn cut(states: States<'_>, r: Ref<Node>) -> Write {
        let length = states.written_in(r).len() as u32;
        let (from, to) = states.chosen(r, length);
        Write {
            kind: "deleteByCut",
            data: None,
            from: from as usize,
            to: to as usize,
            new: Vec::new(),
        }
    }

    /// What is selected in the field was dragged elsewhere.
    pub fn dragged(states: States<'_>, r: Ref<Node>) -> Write {
        Write {
            kind: "deleteByDrag",
            ..Write::cut(states, r)
        }
    }

    /// Which units it takes away.
    pub fn takes(&self) -> [u32; 2] {
        [self.from, self.to].map(|at| at as u32)
    }

    /// A text was dropped in the field, where its caret is.
    pub fn dropped(states: States<'_>, r: Ref<Node>, given: &str) -> Write {
        Write {
            kind: "insertFromDrop",
            ..Write::pasted(states, r, given)
        }
    }

    /// A text comes from there, as far as the field takes it.
    pub fn pasted(states: States<'_>, r: Ref<Node>, given: &str) -> Write {
        let units = states.written_in(r);
        let (from, to) = states.chosen(r, units.len() as u32);
        let (from, to) = (from as usize, to as usize);
        let text = given.replace("\r\n", "\n").replace('\r', "\n");
        let text = match states.is_one(r, &["textarea"]) {
            true => &text[..],
            false => text.trim_end_matches('\n'),
        };
        let new = taken(states, r, text, (&units, [from, to]));
        Write {
            kind: "insertFromPaste",
            data: (!given.is_empty()).then(|| given.to_owned()),
            from,
            to,
            new,
        }
    }

    /// What an input method has under way in the place of what is selected. The field takes it whole until it is written.
    pub fn composed(states: States<'_>, r: Ref<Node>, given: &str, is_last: bool) -> Write {
        let units = states.written_in(r);
        let (from, to) = states.chosen(r, units.len() as u32);
        let (from, to) = (from as usize, to as usize);
        let new = match is_last {
            true => taken(states, r, given, (&units, [from, to])),
            false => given.encode_utf16().collect(),
        };
        Write {
            kind: COMPOSES,
            data: Some(given.to_owned()),
            from,
            to,
            new,
        }
    }

    /// From which unit to which it is once it is written.
    pub fn ends(&self) -> [u32; 2] {
        [self.from, self.from + self.new.len()].map(|at| at as u32)
    }

    /// The event for the text that the field takes.
    pub fn text_event(&self, s: &mut Step<'_, '_>) -> Value {
        let said = text::of_units(s.mem, &self.new);
        text_event(s, said)
    }

    /// Has the event for what was written say that, and not what was to be, also where the field took nothing of it.
    pub fn says_all_written(&mut self) {
        self.data = Some(String::from_utf16_lossy(&self.new));
    }

    /// The same, where nothing is no text.
    pub fn says_written(&mut self) {
        let written = String::from_utf16_lossy(&self.new);
        self.data = Some(written).filter(|written| !written.is_empty());
    }

    /// Whether it writes something, and does no more than take away.
    pub fn is_text(&self) -> bool {
        self.data.is_some() || self.is_line()
    }

    pub fn is_line(&self) -> bool {
        self.kind == "insertLineBreak"
    }

    pub fn event(&self, s: &mut Step<'_, '_>, kind: &str, flags: u16) -> Value {
        let store: &Store = s.interpreter.store;
        let data = self.data.as_ref();
        let data = data.map_or(Value::NULL, |data| text::of_str(s.mem, data));
        let given = [
            ("inputType", Value::name(store.name(self.kind).0)),
            ("data", data),
            ("isComposing", Value::boolean(self.kind == COMPOSES)),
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
    pub fn goes_into(
        &self,
        interpreter: &mut Interpreter<'_>,
        mem: &mut Mem,
        r: Ref<Node>,
    ) -> bool {
        let store: &Store = interpreter.store;
        if self.from == self.to && self.new.is_empty() {
            return false;
        }
        let page = mem.get(r).owner();
        let before = control::value(store, mem, r);
        kept::note_before(mem, page, Some(before));
        let ([from, to], is_back) = frame_selection::in_field(store, mem, r);
        let was = if is_back { [to, from] } else { [from, to] };
        let mut units = States { store, mem }.written_in(r);
        let new = self.new.iter().copied();
        let old: Vec<u16> = units.splice(self.from..self.to, new).collect();
        let value = text::of_units(mem, &units);
        let composed = composition::in_field(interpreter, mem, r);
        control::set_value(mem, r, value);
        if let Some([was, now]) = composed {
            let change = (self.from as u32, old.len() as u32, self.new.len() as u32);
            composition::follows(interpreter, mem, (r, was, now), change);
        }
        let at = (self.from + self.new.len()) as u32;
        frame_selection::choose(interpreter, mem, r, (at, at), false);
        let change = (self.from, &old[..], &self.new[..]);
        edits::note_field(interpreter, mem, (r, self.kind), change, [was, [at; 2]]);
        true
    }
}

/// The event `textInput` of UI Events §A.1 "Legacy UI Events", for a text that is about to be written: by this one React knows it.
pub fn text_event(s: &mut Step<'_, '_>, data: Value) -> Value {
    let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
    let given = [("view", Value::object(global)), ("data", data)];
    let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
    let home = Home::TextEvent;
    let kind = "textInput";
    Value::object(event::create(
        s.interpreter,
        s.mem,
        home,
        kind,
        flags,
        &given,
    ))
}

/// Writes the text in `B` in the field in `A`, once no listener of `textInput` kept it from that, and tells of it.
pub fn writes_text(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    let store: &Store = s.interpreter.store;
    let dispatch = web(store).dispatch;
    let at = s.object(A);
    let given = text::whole(store, s.mem, s.at(B)).to_string();
    let done = Next::Return(Value::UNDEFINED);
    match s.stage() {
        0 => {
            let said = text::of_str(s.mem, &given.replace('\r', "\n"));
            let event = text_event(s, said);
            let given = [event, Value::object(at), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, 1)
        }
        1 if s.at(GOT) != Value::FALSE => {
            // The listener may have changed the field, or taken the focus from it.
            let states = States { store, mem: s.mem };
            let write = write_of(states, at, "", &given, Keys::default());
            let Some(write) = write.filter(|write| !write.new.is_empty()) else {
                return done;
            };
            write.goes_into(s.interpreter, s.mem, at);
            if suggestions::has(States { store, mem: s.mem }, at) {
                let given = [Value::object(at), Value::FALSE];
                tasks::queue(s.interpreter, s.mem, web(store).picker_offers, given);
            }
            let event = write.event(s, "input", 0);
            let given = [event, Value::object(at), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, 2)
        }
        _ => done,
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
