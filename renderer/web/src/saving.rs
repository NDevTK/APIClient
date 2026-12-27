//! HTML §4.6.6 Downloading resources, of an address that no server is asked for: the bytes that a `blob:` address stands for go to who runs the
//! page, which keeps them as a file. They go in pieces, each one a step, so that a page with large ones goes on in between and says no more
//! than is taken.

use crate::member::{thread, web};
use crate::visit::{self, Happened};
use crate::{blob, body, tasks};
use renderer_heap::{Mem, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, D, Next, OWN, Step};
use renderer_js::text;

/// How many bytes go at once.
const PIECE: u32 = 1 << 20;

/// A piece of what a page has the person keep.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Piece {
    /// Those of one file have the same, and `from` says how many bytes were before.
    pub number: u32,
    pub from: u32,
    pub whole: u32,
    /// What the file is called by the element, or empty; its address and its type.
    pub name: String,
    pub address: String,
    pub kind: String,
    pub bytes: Vec<u8>,
}

/// Has what the address stands for kept under this name, where it is one of the page's own store and a person is there to have it. Whether it is
/// one that no server is asked for.
pub fn keeps(interpreter: &mut Interpreter<'_>, mem: &mut Mem, address: Value, name: &str) -> bool {
    let store = interpreter.store;
    let whole = text::whole(store, mem, address).to_string();
    if !whole.starts_with("blob:") {
        return false;
    }
    if thread(interpreter).has_person
        && let Some((bytes, kind)) = blob::found(interpreter, mem, &whole)
    {
        let name = Value::name(store.name(name).0);
        // The page may take the address back at once.
        let given = [address, name, bytes, kind];
        tasks::queue(interpreter, mem, web(store).saves, given);
    }
    true
}

/// The task that says them. `A`: the address, `B`: the name, `C`: the bytes, a unit for each, `D`: their type.
pub fn saves(s: &mut Step<'_, '_>) -> Next {
    const NUMBER: usize = OWN;
    const FROM: usize = OWN + 1;
    let store = s.interpreter.store;
    let bytes = s.at(C);
    let whole = text::len(store, s.mem, bytes);
    if s.stage() == 0 {
        let site = crate::window::site(s.interpreter, s.mem);
        let of = s.mem.edit(site);
        of.saved += 1;
        let number = of.saved;
        s.set_number(NUMBER, number.into());
        s.set_number(FROM, 0.0);
    }
    let [number, from] = [NUMBER, FROM].map(|cell| s.number(cell) as u32);
    let count = PIECE.min(whole - from);
    let piece = text::cut(store, s.mem, bytes, from, count);
    s.work.charge(u64::from(count) / 16);
    let words = |v: Value| text::whole(store, s.mem, v).to_string();
    let [address, name, kind] = [A, B, D].map(|cell| words(s.at(cell)));
    let bytes = body::bytes(store, s.mem, piece);
    visit::happened(s.interpreter, s.mem, || {
        Happened::Saves(Piece {
            number,
            from,
            whole,
            name,
            address,
            kind,
            bytes,
        })
    });
    if from + count == whole {
        return Next::Return(Value::UNDEFINED);
    }
    s.set_number(FROM, (from + count).into());
    s.to(1)
}
