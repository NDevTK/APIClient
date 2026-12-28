//! HTML §4.10 Forms: what a control has beside its attributes, once something other than those said it.

use crate::node::{self, Node};
use renderer_heap::{Mem, Ref, Value, record};

record! {
    pub struct Control = 74 {
        /// The bits of `flag`.
        pub flags: u16,
        /// Of a select whose options were all unselected by a script: how many it had.
        pub count: u32,
                /// The value while its "dirty value flag" is set, or a hole. Of a details element the task that waits to say it was opened or
        /// closed: HTML §4.11.1 "details toggle task tracker".
        pub value: Value,
        /// The form that the parser gave it: HTML §4.10.17.3 "parser inserted flag".
        pub form: Ref<Node>,
        /// "Custom validity error message", or a hole.
        pub message: Value,
        /// HTML §4.10.20 APIs for the text control selections: where it begins and ends. Of a select `start` is 1 more than the place of the option
        /// that a key went to in its open picker, or 0.
        pub start: u32,
        pub end: u32,
        /// Of a control for dates or times, once the person wrote in it or was in one of its fields.
        pub edit: Ref<Edit>,
    }
}

/// What stands for a field without a number in `Edit::fields`, and for one that the control does not have.
pub const NO_NUMBER: i32 = -1;
pub const NO_FIELD: i32 = -2;

record! {
    /// What the person does with the fields of a control for dates or times.
    pub struct Edit = 165 {
        /// 1 where `fields` are what stands in it. The value says that otherwise.
        pub is_own: u16,
        /// The part that has the focus, 0 for the first field.
        pub part: u32,
        pub fields: [i32; 9],
        /// See `Typed`.
        pub repeats: u32,
        /// The keys that write in the field that has the focus, or a hole.
        pub typed: Value,
        pub typed_at: f64,
    }
}

impl Edit {
    /// That of the element, made where there is none.
    pub fn of(mem: &mut Mem, r: Ref<Node>) -> Ref<Edit> {
        let known = node::control(mem, r).and_then(|held| held.edit.some());
        known.unwrap_or_else(|| {
            let (edit, new) = mem.make::<Edit>(0);
            (new.fields, new.typed) = ([NO_NUMBER; 9], Value::HOLE);
            node::control_mut(mem, r).edit = edit;
            edit
        })
    }
}

pub mod flag {
    /// Of an input its checkedness, of an option its selectedness, where it is not what the attribute says: `HELD`.
    pub const ON: u16 = 1;
    pub const HELD: u16 = 1 << 1;
    /// "Dirty checkedness flag" and "dirtiness".
    pub const DIRTY: u16 = 1 << 2;
    /// "Indeterminateness".
    pub const INDETERMINATE: u16 = 1 << 3;
    /// Of a select: `count` says how many options were there when a script selected none.
    pub const NONE: u16 = 1 << 4;
    /// Of a form: "constructing entry list" and "firing submission events".
    pub const COLLECTS: u16 = 1 << 5;
    pub const SUBMITS: u16 = 1 << 6;
    /// The selection was set, and its direction.
    pub const PLACED: u16 = 1 << 7;
    pub const FORWARD: u16 = 1 << 8;
    pub const BACKWARD: u16 = 1 << 9;
    /// `value` is what sanitizing made of another one as an attribute changed, and its "dirty value flag" is not set.
    pub const CLEANED: u16 = 1 << 10;
    /// Of a form: the parser gave it a control that does not lie in it, which stays that form's until one of them is moved.
    pub const GIVES: u16 = 1 << 11;
    /// Of a select: its picker is open.
    pub const OPEN: u16 = 1 << 12;
    /// Of a field: its `selectionchange` waits.
    pub const TELLS: u16 = 1 << 13;
}

impl Control {
    pub fn new(mem: &mut Mem) -> Ref<Control> {
        let (r, new) = mem.make::<Control>(0);
        (new.value, new.message) = (Value::HOLE, Value::HOLE);
        r
    }

    pub fn has(&self, flag: u16) -> bool {
        self.flags & flag != 0
    }

    pub fn set(&mut self, flag: u16, to: bool) {
        self.flags = self.flags & !flag | if to { flag } else { 0 };
    }

    /// What a clone of the element takes over: HTML §4.10.5 and §4.10.11, "the cloning steps".
    pub fn copy(mem: &mut Mem, from: Ref<Control>) -> Ref<Control> {
        let (flags, value) = (mem.get(from).flags, mem.get(from).value);
        let r = Control::new(mem);
        let new = mem.edit(r);
        new.flags = flags & (flag::ON | flag::HELD | flag::DIRTY | flag::INDETERMINATE);
        new.value = value;
        r
    }
}
