//! cssom-view-1 §4.2 The MediaQueryList Interface.
//!
//! Residual: but for its sizes, what the queries are asked of is one machine, Chrome 159 on Linux without a person's settings. The next
//! diffs build: the person's settings with the message that begins a document, the event `change`, and the features as sources whose
//! answers another visit may turn. Absence shows as: a page for narrow or dark windows is met in the wide light one.

use crate::given::{Given, GivenText};
use crate::member::{Built, does, window_of};
use crate::style::tokenized;
use crate::visit::Window;
use crate::{platform, target};
use renderer_base::Text;
use renderer_css::media::{Machine, Media};
use renderer_heap::{List, Mem, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::interpret::Interpreter;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::text;

pub fn machine(window: Window) -> Machine {
    Machine {
        viewport: window.view.map(f64::from),
        screen: window.screen.map(f64::from),
        scale: 1.0,
        color: 8.0,
        words: Vec::new(),
    }
}

/// Whether a list of queries matches.
pub fn matches(interpreter: &Interpreter<'_>, mem: &Mem, text: &Text) -> bool {
    let store = interpreter.store;
    let media = tokenized(text, |text| Media::read(store, text, 0..text.end()));
    media.matches(&machine(window_of(interpreter, mem)))
}

pub const WINDOW: &[Built] = &[does("matchMedia", |call| {
    let (store, text) = (call.interpreter.store, call.text_of(0).expect("a text"));
    let media = tokenized(&text, |text| Media::read(store, text, 0..text.end()));
    let (text, matches) = (
        media.text(),
        media.matches(&machine(window_of(call.interpreter, call.mem))),
    );
    let text = text::of_str(call.mem, &text);
    let state = List::default().extend(call.mem, [text, Value::boolean(matches)]);
    let state = Row::value(Row::of(call.mem, state));
    let r = platform::make(call.interpreter, call.mem, Home::MediaQueryList, state);
    Ok(Value::object(r))
})];

pub const LIST: &[Built] = &[
    does("media", |call| Ok(kept(call, 0))),
    does("matches", |call| Ok(kept(call, 1))),
    does("addListener", |call| {
        let (this, change) = (call.this_node(), call.store().name("change"));
        target::listen(call.interpreter, call.mem, this, change, call.arguments[0]);
        Ok(Value::UNDEFINED)
    }),
    does("removeListener", |call| {
        let (this, change) = (call.this_node(), call.store().name("change"));
        target::unlisten(call.interpreter, call.mem, this, change, call.arguments[0]);
        Ok(Value::UNDEFINED)
    }),
];

fn kept(call: &Call<'_, '_>, cell: u32) -> Value {
    let state = Row::at(platform::state(call.mem, call.this_node()));
    let cells = call.mem.get(state).cells;
    cells.get(call.mem, cell).expect("a text and an answer")
}
