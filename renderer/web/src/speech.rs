//! Web Speech API §4.2 The SpeechSynthesis Interface, of a machine that has no voice.

use crate::given::Given;
use crate::member::{Built, NEW, attribute, does, web};
use crate::{event, platform, tasks};
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::Name;

pub const WINDOW: &[Built] = &[does("speechSynthesis", |call| {
    platform::same(call, "speechSynthesis", Home::SpeechSynthesis)
})];

pub const SYNTHESIS: &[Built] = &[
    does("pending", |_| Ok(Value::FALSE)),
    does("speaking", |_| Ok(Value::FALSE)),
    does("paused", |_| Ok(Value::FALSE)),
    // A page that nobody has touched may not speak, in Chrome 159, and it is told so by the utterance's event.
    does("speak", |call| {
        let utterance = call.given(0);
        let error = Value::name(call.interpreter.store.name("not-allowed").0);
        let given = [("utterance", utterance), ("error", error)];
        let home = Home::SpeechSynthesisErrorEvent;
        let event = event::create(call.interpreter, call.mem, home, "error", 0, &given);
        let given = [Value::object(event), utterance, Value::int(0)];
        let dispatch = web(call.interpreter.store).dispatch;
        tasks::queue(call.interpreter, call.mem, dispatch, given);
        Ok(Value::UNDEFINED)
    }),
    does("cancel", |_| Ok(Value::UNDEFINED)),
    does("pause", |_| Ok(Value::UNDEFINED)),
    does("resume", |_| Ok(Value::UNDEFINED)),
    does("getVoices", |call| {
        Ok(call.interpreter.array(call.mem, List::default()))
    }),
];

/// The cells of an utterance.
const TEXT: u32 = 0;
const LANG: u32 = 1;
const VOICE: u32 = 2;
const VOLUME: u32 = 3;
const RATE: u32 = 4;
const PITCH: u32 = 5;

fn cells(mem: &Mem, r: Ref<Object>) -> Cells {
    *mem.get(Row::at(platform::state(mem, r))).cells
}

fn get<const PLACE: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let cells = cells(call.mem, call.this_node());
    Ok(cells.get(call.mem, PLACE).expect("each member"))
}

fn set<const PLACE: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let clamped = |v: Value, least: f64, most: f64| {
        Value::number(v.as_number().expect("a float").clamp(least, most))
    };
    let v = call.given(0);
    let v = match PLACE {
        VOLUME => clamped(v, 0.0, 1.0),
        RATE => clamped(v, f64::from(0.1_f32), 10.0),
        PITCH => clamped(v, 0.0, 2.0),
        _ => v,
    };
    cells(call.mem, call.this_node()).set(call.mem, PLACE, v);
    Ok(Value::UNDEFINED)
}

pub const UTTERANCE: &[Built] = &[
    does(NEW, |call| {
        let empty = Value::name(Name::EMPTY.0);
        let text = match call.given(0) {
            Value::HOLE => empty,
            text => text,
        };
        let one = Value::int(1);
        let cells = [text, empty, Value::NULL, one, one, one];
        let cells = List::default().extend(call.mem, cells);
        let state = Row::value(Row::of(call.mem, cells));
        let home = Home::SpeechSynthesisUtterance;
        let r = platform::make(call.interpreter, call.mem, home, state);
        platform::made(call, r)
    }),
    attribute("text", get::<TEXT>, set::<TEXT>),
    attribute("lang", get::<LANG>, set::<LANG>),
    attribute("voice", get::<VOICE>, set::<VOICE>),
    attribute("volume", get::<VOLUME>, set::<VOLUME>),
    attribute("rate", get::<RATE>, set::<RATE>),
    attribute("pitch", get::<PITCH>, set::<PITCH>),
];
