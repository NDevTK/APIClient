//! HTML §8.10.1.6 PDF viewing support: the plugins and the types that every page finds, whose names the standard fixes.

use crate::given::{Given, GivenText};
use crate::member::{Built, does};
use crate::platform;
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, ObjectValue};
use renderer_js::property::{Got, Key, Place, Property};
use renderer_js::store::{CONFIGURABLE, ENUMERABLE, Name, Store};

const PLUGINS: [&str; 5] = [
    "PDF Viewer",
    "Chrome PDF Viewer",
    "Chromium PDF Viewer",
    "Microsoft Edge PDF Viewer",
    "WebKit built-in PDF",
];
const TYPES: [&str; 2] = ["application/pdf", "text/pdf"];
const DESCRIPTION: &str = "Portable Document Format";
const SUFFIX: &str = "pdf";

/// What a list of either kind has, by the names it goes by.
fn listed(home: Home) -> &'static [&'static str] {
    match home {
        Home::PluginArray => &PLUGINS,
        _ => &TYPES,
    }
}

pub fn is_list(home: Home) -> bool {
    matches!(home, Home::PluginArray | Home::Plugin | Home::MimeTypeArray)
}

pub fn count(home: Home) -> u32 {
    listed(home).len() as u32
}

pub fn names(store: &Store, home: Home) -> Vec<Name> {
    listed(home).iter().map(|name| store.name(name)).collect()
}

/// The item of a list. A plugin and a type have for a state their number, and beside it the object they were made by.
fn item(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, i: u32) -> Option<Value> {
    let home = platform::interface_of(interpreter.store, mem, r)?;
    let name = listed(home).get(i as usize)?;
    let made = match home {
        Home::PluginArray => Home::Plugin,
        _ => Home::MimeType,
    };
    let key = platform::own_name(interpreter.store, name);
    if let Some(kept) = interpreter.own_name(mem, r, key) {
        return Some(kept.value);
    }
    let new = platform::make(interpreter, mem, made, Value::int(i as i32));
    let above = platform::own_name(interpreter.store, "above");
    platform::keep(interpreter, mem, new, above, Value::object(r));
    // The types of a plugin are new ones each time, as in Chrome 159.
    if home != Home::Plugin {
        platform::keep(interpreter, mem, r, key, Value::object(new));
    }
    Some(Value::object(new))
}

fn place_of(store: &Store, home: Home, name: Name) -> Option<u32> {
    let place = listed(home).iter().position(|of| store.name(of) == name);
    place.map(|place| place as u32)
}

/// Web IDL §3.9 [[GetOwnProperty]] of a list: an index, or a name that nothing above the object has.
pub fn own(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    home: Home,
    key: Key,
) -> Option<Property> {
    let (place, attributes) = match key {
        Key::Open(_) => return None,
        Key::Index(i) => (i, ENUMERABLE | CONFIGURABLE),
        Key::Name(name) => {
            let place = place_of(interpreter.store, home, name)?;
            let above = mem.get(r).prototype;
            if !above.is_none() && !matches!(interpreter.get(mem, above, key), Got::Absent) {
                return None;
            }
            (place, CONFIGURABLE)
        }
    };
    let value = item(interpreter, mem, r, place)?;
    Some(Property {
        value,
        attributes,
        place: Place::Computed,
    })
}

fn home(call: &Call<'_, '_>) -> Home {
    let home = platform::interface_of(call.interpreter.store, call.mem, call.this_node());
    home.expect("checked by who calls")
}

fn length(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    Ok(Value::int(count(home(call)) as i32))
}

fn at(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (this, i) = (call.this_node(), call.number(0) as u32);
    let found = item(call.interpreter, call.mem, this, i);
    Ok(found.unwrap_or(Value::NULL))
}

fn named(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (this, name) = (call.this_node(), call.name_of(0));
    let found = place_of(call.interpreter.store, home(call), name);
    let found = found.and_then(|i| item(call.interpreter, call.mem, this, i));
    Ok(found.unwrap_or(Value::NULL))
}

/// The text of a plugin or a type that `of` finds by its number.
fn text(call: &Call<'_, '_>, of: impl FnOnce(usize) -> &'static str) -> Result<Value, Stop> {
    let number = platform::state(call.mem, call.this_node()).as_int();
    let text = of(number.expect("its number") as usize);
    Ok(Value::name(call.interpreter.store.name(text).0))
}

pub const LIST: &[Built] = &[
    does("length", length),
    does("item", at),
    does("namedItem", named),
];

pub const PLUGIN_LIST: &[Built] = &[does("refresh", |_| Ok(Value::UNDEFINED))];

pub const PLUGIN: &[Built] = &[
    does("name", |call| text(call, |i| PLUGINS[i])),
    does("description", |call| text(call, |_| DESCRIPTION)),
    does("filename", |call| text(call, |_| "internal-pdf-viewer")),
];

pub const TYPE: &[Built] = &[
    does("type", |call| text(call, |i| TYPES[i])),
    does("description", |call| text(call, |_| DESCRIPTION)),
    does("suffixes", |call| text(call, |_| SUFFIX)),
    does("enabledPlugin", |call| {
        let name = platform::own_name(call.interpreter.store, "above");
        let this = call.this_node();
        let above = call.interpreter.own_name(call.mem, this, name);
        let above = above.expect("a type was made by its list").value;
        if home_is_plugin(call, above) {
            return Ok(above);
        }
        // One of the navigator's own list is of the first plugin.
        let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
        let list = navigator_list(interpreter, mem, "plugins", Home::PluginArray);
        let list = list.as_object().expect("an object");
        let first = item(interpreter, mem, list, 0);
        Ok(first.expect("there is one"))
    }),
];

fn home_is_plugin(call: &Call<'_, '_>, v: Value) -> bool {
    let r = v.as_object().expect("an object");
    platform::interface_of(call.interpreter.store, call.mem, r) == Some(Home::Plugin)
}

/// A list of the window's navigator.
fn navigator_list(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    name: &str,
    home: Home,
) -> Value {
    use renderer_js::realm::Intrinsic;
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    let navigator = platform::same_of(interpreter, mem, global, "navigator", Home::Navigator);
    let navigator = navigator.as_object().expect("an object");
    platform::same_of(interpreter, mem, navigator, name, home)
}

pub const NAVIGATOR: &[Built] = &[
    does("plugins", |call| {
        platform::same(call, "plugins", Home::PluginArray)
    }),
    does("mimeTypes", |call| {
        platform::same(call, "mimeTypes", Home::MimeTypeArray)
    }),
];
