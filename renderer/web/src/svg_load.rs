//! SVG §15.8 "Event attributes": the `load` event of an svg element, which Chrome 159 has as Blink's SVGSVGElement:
//! one inside of another gets it where its parser is behind it, in a fragment too, and the others in front of the window's.
//!
//! Residual. Not covered: what is in an inner one and still loads, an image or a script, for which Blink waits; and the order of the outer
//! ones, which Blink takes from a set of addresses and this from the tree. The next diff builds: that wait, in `image::answered` and
//! `script::loaded`. Absence shows as such an event before that of the image.

use crate::event;
use crate::loading::Reads;
use crate::member::web;
use crate::target::{self, OUTSIDE, flag};
use crate::tree::PIECE;
use crate::window;
use renderer_content::store::Name;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row, tag};

pub const CELLS: u8 = 4;

/// Those of these elements, whose parser is behind them, that hear of it, as `loads` takes them. Hole where none does.
pub fn heard(interpreter: &mut Interpreter<'_>, mem: &mut Mem, all: Vec<Ref<Node>>) -> Value {
    let document = window::document(interpreter, mem);
    let mut heard = Vec::new();
    for r in all {
        if mem.get(r).owner() == document && hears(interpreter, mem, r) {
            heard.push(Value::object(r));
        }
    }
    if heard.is_empty() {
        return Value::HOLE;
    }
    let row = List::default().extend(mem, heard);
    Value::handle::<{ tag::STATE }, _>(Row::of(mem, row))
}

/// `heard` of a parser that rests, unless something else comes first, which it then rests for.
pub fn ended(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    reads: Reads,
    rest: renderer_html::Rest,
) -> Value {
    use renderer_html::Rest;
    match rest {
        Rest::Script(_) | Rest::Custom => Value::HOLE,
        _ => {
            let all = reads.take_ended(mem);
            heard(interpreter, mem, all)
        }
    }
}

/// Blink's HasLoadListener: whether it has a listener itself, or an element around it one that captures.
fn hears(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> bool {
    let kind = interpreter.store.name("load");
    if target::has(interpreter, mem, r, kind) {
        return true;
    }
    let mut at = r;
    loop {
        let parent = mem.get(at).parent();
        at = match parent.some() {
            Some(parent) if mem.get(parent).is_a(Kind::Element) => parent,
            Some(parent) if mem.get(parent).is_a(Kind::Fragment) => mem.get(parent).host(),
            _ => return false,
        };
        if at.is_none() {
            return false;
        }
        let list = target::heard(interpreter, mem, at, kind);
        let captures = list.is_some_and(|list| {
            target::all(mem, list).any(|r| {
                let of = mem.get(r);
                of.kind == Value::name(kind.0) && of.flags & flag::CAPTURE != 0
            })
        });
        if captures {
            return true;
        }
    }
}

/// Fires the event at the elements in the row in `A`, or, where that is a hole, at those of the document that no other is around. `B`:
/// whether a script waits below.
pub fn loads(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    const ALL: usize = OWN + 1;
    const NEXT: usize = OWN + 2;
    const GOT: usize = OWN + 3;
    const FINDS: i32 = 1;
    const FIRES: i32 = 2;
    match s.stage() {
        0 => {
            s.set_number(NEXT, 0.0);
            let given = s.at(A);
            if given != Value::HOLE {
                return s.give(ALL, given, FIRES);
            }
            let row = Row::of(s.mem, List::default());
            s.set(ALL, Value::handle::<{ tag::STATE }, _>(row));
            let document = window::document(s.interpreter, s.mem);
            s.give(AT, Value::object(document), FINDS)
        }
        FINDS => {
            let document = window::document(s.interpreter, s.mem);
            let mut at = s.object(AT);
            for _ in 0..PIECE {
                s.work.charge(1);
                let node = s.mem.get(at);
                if node.is_a(Kind::Element)
                    && node.name() == QName::svg(Name::SVG)
                    && node::is_outer_svg(s.mem, at)
                    && hears(s.interpreter, s.mem, at)
                {
                    let row = Row::at(s.at(ALL));
                    let cells =
                        std::mem::take(&mut s.mem.edit(row).cells).push(s.mem, Value::object(at));
                    s.mem.edit(row).cells = cells;
                }
                match node::composed_after(s.mem, document, at) {
                    Some(next) => at = next,
                    None => return s.to(FIRES),
                }
            }
            s.give(AT, Value::object(at), FINDS)
        }
        _ => {
            let next = s.number(NEXT);
            let cells = *s.mem.get(Row::at(s.at(ALL))).cells;
            let Some(r) = cells.get(s.mem, next as u32) else {
                return Next::Return(Value::UNDEFINED);
            };
            s.set_number(NEXT, next + 1.0);
            let new = event::create(s.interpreter, s.mem, Home::Event, "load", 0, &[]);
            let how = if s.at(B) == Value::TRUE { 0 } else { OUTSIDE };
            let given = [Value::object(new), r, Value::int(how)];
            s.run(web(s.interpreter.store).dispatch, given, GOT, FIRES)
        }
    }
}
