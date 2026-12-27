//! HTML §8.9.1 Simple dialogs: a script that stands still until the person has answered it, and with it every document of its agent.
//!
//! Where nobody has the page before them an alert is told to who runs it and is over, and what a person says to the others is a source of
//! theirs, that no attacker sets: both answers of a confirm are paths.
//!
//! Residual. Not covered: a dialog that a listener of `pagehide` or `beforeunload` asks for, which Chrome does not show. The next diff builds: a mark
//! of the document that is left (`unload`). Absence shows as: such a dialog over the page that the person goes to.

use crate::given::Given;
use crate::member::{Built, steps, thread};
use crate::url_record::answer;
use crate::visit::{self, Happened};
use crate::{frames, window};
use renderer_content::code::Compare;
use renderer_heap::{Mem, Ref, Value, record};
use renderer_js::machine::{Machine, Next, OWN, Step};
use renderer_js::object::tag;
use renderer_js::store::{Name, Store};
use renderer_js::unknown::Question;
use renderer_js::{need, text};

record! {
    /// One that a person has before them.
    pub struct Dialog = 162 {
        /// 1 once it was answered, and 2 if by OK.
        answered: u16,
        number: u32,
        /// What they wrote into a prompt.
        text: Value,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Alert,
    Confirm,
    Prompt,
}

/// The name under which the host is told that a script waits for one.
const WAITS: &str = "dialog";

pub const WINDOW: &[Built] = &[
    steps("alert", 2, |s| asks(s, Kind::Alert)),
    steps("confirm", 2, |s| asks(s, Kind::Confirm)),
    steps("prompt", 2, |s| asks(s, Kind::Prompt)),
];

fn asks(s: &mut Step<'_, '_>, kind: Kind) -> Next {
    const GOT: usize = OWN;
    const NUMBER: usize = OWN + 1;
    const ANSWERED: i32 = 1;
    const READ: i32 = 2;
    const WROTE: i32 = 3;
    let store = s.interpreter.store;
    let nothing = match kind {
        Kind::Alert => Value::UNDEFINED,
        Kind::Confirm => Value::FALSE,
        Kind::Prompt => Value::NULL,
    };
    let empty = Value::name(Name::EMPTY.0);
    let given = |s: &Step<'_, '_>, i: usize| match s.given(i) {
        Value::HOLE | Value::UNDEFINED => empty,
        v => v,
    };
    let source = |of: String| Value::name(store.name(&of).0);
    let word = |of: &str| Value::name(store.name(of).0);
    match s.stage() {
        0 => {
            let (said, first) = (given(s, 0), given(s, 1));
            let has_person = thread(s.interpreter).has_person;
            if kind == Kind::Alert && !has_person {
                let name = Value::name(store.name("alert").0);
                return s.run(Machine::Host, [name, said], GOT, READ);
            }
            if !frames::flags(s.interpreter, s.mem).may_show_dialogs() {
                return Next::Return(nothing);
            }
            let site = window::site(s.interpreter, s.mem);
            let of = s.mem.edit(site);
            of.dialogs += 1;
            let number = of.dialogs;
            if has_person {
                let whole = |v: Value| text::whole(store, s.mem, v).to_string();
                let (said, first) = (whole(said), whole(first));
                visit::happened(s.interpreter, s.mem, || Happened::Asks {
                    number,
                    kind,
                    said,
                    first,
                });
                let (r, new) = s.mem.make::<Dialog>(0);
                (new.number, new.text) = (number, empty);
                let r = Value::handle::<{ tag::STATE }, _>(r);
                let name = Value::name(store.name(WAITS).0);
                return s.run(Machine::Host, [name, r], GOT, ANSWERED);
            }
            s.set_number(NUMBER, number.into());
            let of = if kind == Kind::Confirm {
                "confirm"
            } else {
                "prompt"
            };
            let given = [source(format!("answer {number} to {of}")), word("false")];
            s.run(Machine::ReadSource, given, GOT, READ)
        }
        ANSWERED => {
            let r = s.at(GOT).as_handle::<{ tag::STATE }, Dialog>();
            let of = s.mem.get(r.expect("the dialog that was answered"));
            Next::Return(match kind {
                _ if of.answered != 2 => nothing,
                Kind::Alert => Value::UNDEFINED,
                Kind::Confirm => Value::TRUE,
                Kind::Prompt => of.text,
            })
        }
        READ if kind == Kind::Alert => Next::Return(nothing),
        READ => {
            let is_ok = Question::Compare(Compare::StrictEqual, s.at(GOT), word("true"));
            if !need!(answer(s, is_ok)) {
                return Next::Return(nothing);
            }
            if kind == Kind::Confirm {
                return Next::Return(Value::TRUE);
            }
            let number = s.number(NUMBER);
            let given = [source(format!("text {number} of prompt")), given(s, 1)];
            s.run(Machine::ReadSource, given, GOT, WROTE)
        }
        _ => Next::Return(s.at(GOT)),
    }
}

/// The dialog that a script waits for since the host was told this of it.
pub fn opened(store: &Store, call: Name, value: Value) -> Option<Ref<Dialog>> {
    (call == store.name(WAITS)).then(|| {
        let r = value.as_handle::<{ tag::STATE }, _>();
        r.expect("the record of a dialog")
    })
}

/// The person has answered the dialog of this number: what the script that waits for it gets.
pub fn answers(
    store: &Store,
    mem: &mut Mem,
    r: Ref<Dialog>,
    (number, is_ok, said): (u32, bool, &str),
) {
    if mem.get(r).number == number {
        let said = Value::name(store.name(said).0);
        let of = mem.edit(r);
        (of.answered, of.text) = (1 + u16::from(is_ok), said);
    }
}

impl Dialog {
    pub fn is_answered(&self) -> bool {
        self.answered != 0
    }
}
