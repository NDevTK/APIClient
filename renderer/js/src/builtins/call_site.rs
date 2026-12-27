//! V8's CallSite objects, which `Error.prepareStackTrace` gets: <https://v8.dev/docs/stack-trace-api>, as Chrome 159 has them.

use crate::builtins::{self, Call, Native, Role, Stop, now};
use crate::object::{Class, Row};
use crate::realm::Intrinsic::{CallSitePrototype, Global};
use crate::text;
use crate::trace;
use renderer_heap::Value;

pub const NATIVES: &[Native] = &[
    now(Global, "CallSite", 0, |call| {
        Err(call.type_error("Illegal constructor"))
    })
    .role(Role::Abstract(Some(CallSitePrototype as builtins::Home))),
    now(CallSitePrototype, "getColumnNumber", 0, |call| {
        number(call, |place| place.column)
    }),
    now(CallSitePrototype, "getEnclosingColumnNumber", 0, |call| {
        enclosing(call, false)
    }),
    now(CallSitePrototype, "getEnclosingLineNumber", 0, |call| {
        enclosing(call, true)
    }),
    now(CallSitePrototype, "getEvalOrigin", 0, |call| {
        let origin = place(call)?.and_then(|place| place.origin);
        Ok(origin.map_or(Value::UNDEFINED, |origin| text::of_str(call.mem, &origin)))
    }),
    now(CallSitePrototype, "getFileName", 0, |call| {
        file(call, false)
    }),
    // Neither says anything of a function or a `this`, whatever the strictness: Chrome 159.
    now(CallSitePrototype, "getFunction", 0, |call| {
        site(call).map(|_| Value::UNDEFINED)
    }),
    now(CallSitePrototype, "getFunctionName", 0, |call| {
        let site = site(call)?;
        let name = call.interpreter.name_in_trace(call.mem, site);
        Ok(or_null(call, name))
    }),
    now(CallSitePrototype, "getLineNumber", 0, |call| {
        number(call, |place| place.line)
    }),
    now(CallSitePrototype, "getMethodName", 0, |call| {
        let site = site(call)?;
        let name = call.interpreter.name_in_trace(call.mem, site);
        let method = call
            .interpreter
            .method_in_trace(call.mem, site, name.as_deref());
        Ok(or_null(call, method))
    }),
    now(CallSitePrototype, "getPosition", 0, |call| {
        let place = place(call)?;
        Ok(Value::number(
            place.map_or(0.0, |place| f64::from(place.at)),
        ))
    }),
    now(CallSitePrototype, "getPromiseIndex", 0, |call| {
        site(call).map(|_| Value::NULL)
    }),
    now(CallSitePrototype, "getScriptNameOrSourceURL", 0, |call| {
        file(call, true)
    }),
    now(CallSitePrototype, "getThis", 0, |call| {
        site(call).map(|_| Value::UNDEFINED)
    }),
    now(CallSitePrototype, "getTypeName", 0, |call| {
        let site = site(call)?;
        let class = call.interpreter.type_in_trace(call.mem, site);
        Ok(or_null(call, class))
    }),
    now(CallSitePrototype, "isAsync", 0, |call| {
        site(call).map(|_| Value::FALSE)
    }),
    now(CallSitePrototype, "isConstructor", 0, |call| {
        site(call).map(|site| Value::boolean(site.constructs))
    }),
    now(CallSitePrototype, "isEval", 0, |call| {
        let origin = place(call)?.and_then(|place| place.origin);
        Ok(Value::boolean(origin.is_some()))
    }),
    now(CallSitePrototype, "isNative", 0, |call| {
        site(call).map(|_| Value::FALSE)
    }),
    now(CallSitePrototype, "isPromiseAll", 0, |call| {
        site(call).map(|_| Value::FALSE)
    }),
    now(CallSitePrototype, "isToplevel", 0, |call| {
        let site = site(call)?;
        Ok(Value::boolean(
            call.interpreter.is_top_level(call.mem, site),
        ))
    }),
    now(CallSitePrototype, "toString", 0, |call| {
        let site = site(call)?;
        let line = call.interpreter.line_in_trace(call.mem, site);
        Ok(text::of_str(call.mem, &line))
    }),
];

fn site(call: &mut Call<'_, '_>) -> Result<trace::Call, Stop> {
    let r = call.this_of(Class::CallSite, "CallSite")?;
    let row = Row::at(call.mem.get(r).own_cell(0));
    let of = trace::Call::at(call.mem, *call.mem.get(row).cells, 0);
    Ok(of.expect("the call that it is of"))
}

fn place(call: &mut Call<'_, '_>) -> Result<Option<trace::Place>, Stop> {
    let site = site(call)?;
    Ok(call.interpreter.place_in_trace(call.mem, site))
}

fn or_null(call: &mut Call<'_, '_>, text: Option<String>) -> Value {
    text.map_or(Value::NULL, |text| text::of_str(call.mem, &text))
}

fn number(call: &mut Call<'_, '_>, of: impl Fn(&trace::Place) -> u32) -> Result<Value, Stop> {
    let place = place(call)?;
    Ok(place.map_or(Value::NULL, |place| Value::number(f64::from(of(&place)))))
}

/// Where the function of the call begins.
fn enclosing(call: &mut Call<'_, '_>, line: bool) -> Result<Value, Stop> {
    let site = site(call)?;
    let begins = call.interpreter.function_in_trace(call.mem, site);
    Ok(begins.map_or(Value::NULL, |(l, column)| {
        Value::number(f64::from(if line { l } else { column }))
    }))
}

/// The address of the text; with `said` that of one which was evaluated says what it is called.
fn file(call: &mut Call<'_, '_>, said: bool) -> Result<Value, Stop> {
    let place = place(call)?;
    let Some(place) = place else {
        return Ok(Value::NULL);
    };
    let is_said = said || place.origin.is_none();
    let address = place.address.filter(|_| is_said);
    Ok(address.map_or(Value::UNDEFINED, |address| text::of_str(call.mem, &address)))
}
