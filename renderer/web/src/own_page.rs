//! A page of the browser's own, such as the panel beside the person's page: it has no server and no script, and its body holds the markup
//! that the browser gives it, another one each time that it has something else to show.

use crate::markup::Gives;
use crate::member::web;
use crate::state::States;
use crate::{document, tasks, tree, view, window};
use renderer_content::store::Name;
use renderer_dom::attributes;
use renderer_dom::node::Node;
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::text;

/// Has the body hold this markup, in a task of its own, and the element of this id be seen, where it names one.
pub fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem, markup: &str, seen: &str) {
    let given = [markup, seen].map(|of| text::of_str(mem, of));
    tasks::queue(interpreter, mem, web(interpreter.store).fill, given);
}

/// The markup in `A` becomes what is in the body, and then the element whose id is in `B` is brought into what is seen of the page.
pub fn fill(s: &mut Step<'_, '_>) -> Next {
    const NEW: usize = OWN;
    let store = s.interpreter.store;
    let document = window::document(s.interpreter, s.mem);
    let body = document::body(s.mem, document);
    match s.stage() {
        0 => {
            let body = Value::object(body);
            let by = Value::int(Gives::Inner as i32);
            let given = [body, body, s.at(A), by, Value::FALSE];
            s.run(web(store).parse, given, NEW, 1)
        }
        1 => {
            let new = s.object(NEW);
            tree::fill(s, new, body, NEW, 2)
        }
        _ => {
            let id = text::whole(store, s.mem, s.at(B));
            let name = QName::plain(Name::ID);
            let is_it = |r: &Ref<Node>| {
                let node = s.mem.get(*r);
                let own = node
                    .is_a(Kind::Element)
                    .then(|| attributes::get(s.mem, *r, name));
                own.flatten()
                    .is_some_and(|own| text::whole(store, s.mem, own) == id)
            };
            let mut count = 0;
            let found = {
                let states = States { store, mem: s.mem };
                let mut all = states.tree(body).inspect(|_| count += 1);
                all.find(is_it).filter(|_| !id.is_empty())
            };
            s.work.charge(count);
            match found {
                Some(r) => s.run_last(web(store).nears, [Value::object(r)]),
                None => Next::Return(Value::UNDEFINED),
            }
        }
    }
}

/// The element in `A` is brought into what is seen by as short a way as there is.
pub fn nears(s: &mut Step<'_, '_>) -> Next {
    let r = s.object(A);
    view::bring(s, r, "auto", ["nearest"; 2], false)
}
