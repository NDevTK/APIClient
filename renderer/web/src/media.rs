//! cssom-view-1 §4.2 The MediaQueryList Interface.
//!
//! Residual: what the queries are asked of is one machine, the window of Chrome 159 on Linux without a person's settings, as its
//! navigator is. The message that begins a document brings the real one; with it come the event `change`, and the features as
//! sources whose answers another visit may turn. Absence shows as: a page for narrow or dark windows is met in the wide light one.

use crate::given::{Given, GivenText};
use crate::member::{Built, does};
use crate::style::tokenized;
use crate::{ambient, platform, target};
use renderer_css::media::{Machine, Media};
use renderer_heap::{List, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::text;

pub fn machine() -> Machine {
    Machine {
        viewport: ambient::VIEW.map(f64::from),
        screen: ambient::SCREEN_SIZE.map(f64::from),
        scale: 1.0,
        color: 8.0,
        words: Vec::new(),
    }
}

pub const WINDOW: &[Built] = &[does("matchMedia", |call| {
    let (store, text) = (call.interpreter.store, call.text_of(0).expect("a text"));
    let media = tokenized(&text, |text| Media::read(store, text, 0..text.end()));
    let (text, matches) = (media.text(), media.matches(&machine()));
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
