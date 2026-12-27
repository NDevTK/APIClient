//! What a window says of the browser and the machine: HTML §8.11 System state and capabilities, and the Console standard's
//! namespace.

use crate::frames;
use crate::given::Given;
use crate::member::{Built, does, steps};
use crate::visit::Window;
use crate::{platform, window};
use renderer_heap::{List, Value};
use renderer_idl::Home;
use renderer_js::builtins::{self, Call, Constant, Made, Native, Role, Run, Stop, Tables};
use renderer_js::machine::{Machine, Next, Step, operands};
use renderer_js::need;
use renderer_js::object::{Class, ObjectValue};
use renderer_js::realm::Intrinsic;
use renderer_js::store::{HIDDEN, Name, PLAIN};

/// What of a Navigator is one text in every Chrome, and what the visit says of it (`visit::Browser`).
const TEXTS: [(&str, &str); 6] = [
    ("appCodeName", "Mozilla"),
    ("appName", "Netscape"),
    ("product", "Gecko"),
    ("productSub", "20030107"),
    ("vendor", "Google Inc."),
    ("vendorSub", ""),
];

fn text(call: &Call<'_, '_>, name: &str) -> Value {
    let of = TEXTS.iter().find(|of| of.0 == name);
    Value::name(call.store().name(of.expect("a text of the table").1).0)
}

macro_rules! texts {
    ($($name:literal,)*) => { &[$(does($name, |call| Ok(text(call, $name))),)*] };
}

pub const NAVIGATOR_TEXTS: &[Built] = texts![
    "appCodeName",
    "appName",
    "product",
    "productSub",
    "vendor",
    "vendorSub",
];

/// The user agent, the platform, and the languages.
fn browser(call: &Call<'_, '_>) -> [Value; 3] {
    call.mem
        .get(window::window(call.interpreter, call.mem))
        .browser
}

/// The part of the user agent or of the languages that `part` takes.
fn part_of(call: &Call<'_, '_>, v: Value, part: fn(&str) -> &str) -> Value {
    let whole = renderer_js::text::whole(call.store(), call.mem, v).to_string();
    Value::name(call.store().name(part(&whole)).0)
}

pub const NAVIGATOR: &[Built] = &[
    does("userAgent", |call| Ok(browser(call)[0])),
    does("platform", |call| Ok(browser(call)[1])),
    does("appVersion", |call| {
        Ok(part_of(call, browser(call)[0], |whole| {
            whole.strip_prefix("Mozilla/").unwrap_or(whole)
        }))
    }),
    does("language", |call| {
        Ok(part_of(call, browser(call)[2], |all| {
            all.split(' ').next().unwrap_or(all)
        }))
    }),
    does("languages", |call| {
        let this = call.this.as_object().expect("checked by who calls");
        let key = platform::own_name(call.store(), "languages");
        if let Some(kept) = call.interpreter.own_name(call.mem, this, key) {
            return Ok(kept.value);
        }
        let all = renderer_js::text::whole(call.store(), call.mem, browser(call)[2]).to_string();
        let all: Vec<Value> = all
            .split(' ')
            .map(|name| Value::name(call.store().name(name).0))
            .collect();
        let all = List::default().extend(call.mem, all);
        let array = call.interpreter.array(call.mem, all);
        let r = array.as_object().expect("an array");
        call.interpreter.restrict(call.mem, r, true);
        platform::keep(call.interpreter, call.mem, this, key, array);
        Ok(array)
    }),
    does("onLine", |_| Ok(Value::TRUE)),
    does("cookieEnabled", |_| Ok(Value::TRUE)),
    does("pdfViewerEnabled", |_| Ok(Value::TRUE)),
    does("webdriver", |_| Ok(Value::FALSE)),
    does("hardwareConcurrency", |_| Ok(Value::int(8))),
    does("maxTouchPoints", |_| Ok(Value::int(0))),
    does("javaEnabled", |_| Ok(Value::FALSE)),
];

/// CSSOM View §4 and §5: the sizes of the page's window and of the screen, in CSS pixels, as `visit::Window` has them.
///
/// Residual. Not covered: a size as an unknown. The next diff builds: the width as a source, so that a path takes the arm of another one.
/// Absence shows as: a request that only a narrow window makes and that has no record.
fn sizes(call: &Call<'_, '_>) -> Window {
    window::sizes(call.interpreter, call.mem)
}

fn inner<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    need!(frames::measures(s));
    let side = window::sizes(s.interpreter, s.mem).view[AXIS];
    Next::Return(Value::int(side as i32))
}

const fn pixels<const N: u32>(name: &'static str) -> Built {
    does(name, |_| Ok(Value::int(N as i32)))
}

pub const VIEWS: &[Built] = &[
    steps("innerWidth", 0, inner::<0>),
    steps("innerHeight", 0, inner::<1>),
    does("outerWidth", |call| {
        Ok(Value::int(sizes(call).outer[0] as i32))
    }),
    does("outerHeight", |call| {
        Ok(Value::int(sizes(call).outer[1] as i32))
    }),
    pixels::<1>("devicePixelRatio"),
    pixels::<0>("screenX"),
    pixels::<0>("screenY"),
    pixels::<0>("screenLeft"),
    pixels::<0>("screenTop"),
    does("screen", |call| {
        platform::same(call, "screen", Home::Screen)
    }),
];

pub const SCREEN: &[Built] = &[
    does("width", |call| Ok(Value::int(sizes(call).screen[0] as i32))),
    does("height", |call| {
        Ok(Value::int(sizes(call).screen[1] as i32))
    }),
    does("availWidth", |call| {
        Ok(Value::int(sizes(call).screen[0] as i32))
    }),
    does("availHeight", |call| {
        Ok(Value::int(sizes(call).screen[1] as i32))
    }),
    pixels::<24>("colorDepth"),
    pixels::<24>("pixelDepth"),
];

fn is_hidden(call: &Call<'_, '_>) -> bool {
    let window = crate::window::window(call.interpreter, call.mem);
    call.mem.get(window).is_hidden != 0
}

pub fn hidden(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    Ok(Value::boolean(is_hidden(call)))
}

pub fn visibility(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let state = if is_hidden(call) { "hidden" } else { "visible" };
    Ok(Value::name(call.store().name(state).0))
}

/// What a document says of the person before it: HTML §6.2 Page visibility and §6.6.6 hasFocus(), of a page that is looked at.
pub const DOCUMENT: &[Built] = &[
    does("hidden", hidden),
    does("visibilityState", visibility),
    does("hasFocus", |call| {
        let page = crate::window::document(call.interpreter, call.mem);
        let is_its = call.this == Value::object(page);
        let has = is_its && crate::page_focus::has(call.interpreter, call.mem);
        Ok(Value::boolean(has))
    }),
    crate::member::steps("referrer", 1, |s| {
        let this = s.object(renderer_js::machine::B);
        if this == crate::window::document(s.interpreter, s.mem) {
            return crate::window::read::<10>(s);
        }
        renderer_js::machine::Next::Return(Value::name(renderer_js::store::Name::EMPTY.0))
    }),
    does("location", |call| {
        let window = crate::window::window(call.interpreter, call.mem);
        let of = call.mem.get(window);
        let is_ours = call.this == Value::object(of.document);
        Ok(if is_ours { of.location } else { Value::NULL })
    }),
];

pub const WINDOW: &[Built] = &[
    does("navigator", |call| {
        platform::same(call, "navigator", Home::Navigator)
    }),
    does("clientInformation", |call| {
        platform::same(call, "navigator", Home::Navigator)
    }),
    does("performance", |call| {
        platform::same(call, "performance", Home::Performance)
    }),
    // HTML §8.9.1 Simple dialogs. Who drives the page is told the text, and nobody waits for an answer.
    //
    // In a sandbox without `allow-modals` Chrome shows none and says so on the console, and the program that called it ran as well: see
    // `Pages::sandbox`. Residual. Not covered: a listener of `beforeunload`, which may not open one either. The next diff builds: the
    // same said of it. Absence shows as: a finding in such a listener that promises a dialog.
    does("alert", |call| {
        let said = match call.given(0) {
            Value::HOLE => Value::name(Name::EMPTY.0),
            said => said,
        };
        let said = [Value::name(call.store().name("alert").0), said];
        Err(Stop::Run(Machine::Host, operands(said)))
    }),
];

/// Console §1 Namespace console. Without somebody who looks a method writes nowhere, and then it does nothing else either: no
/// argument is converted and no getter of one runs, as in Chrome with its tools closed.
///
/// Residual: a person who opens the tools wants to read it. The message that carries a console's lines brings the printer.
const METHODS: [&str; 22] = [
    "debug",
    "error",
    "info",
    "log",
    "warn",
    "dir",
    "dirxml",
    "table",
    "trace",
    "group",
    "groupCollapsed",
    "groupEnd",
    "clear",
    "count",
    "countReset",
    "assert",
    "profile",
    "profileEnd",
    "time",
    "timeLog",
    "timeEnd",
    "timeStamp",
];

fn nothing(_: &mut Call<'_, '_>) -> Result<Value, Stop> {
    Ok(Value::UNDEFINED)
}

pub fn console(tables: &mut Tables) {
    let home = tables.homes.len() as builtins::Home;
    tables.homes.push(Made {
        class: Class::Ordinary,
        above: Some(Intrinsic::ObjectPrototype as builtins::Home),
    });
    for name in METHODS {
        let method = Native::of(home, name, 0, Run::Now(nothing)).role(Role::Fixed(PLAIN));
        tables.natives.push(method);
    }
    let global = Intrinsic::Global as builtins::Home;
    tables
        .constants
        .push((global, "console", Constant::Home(home), HIDDEN));
    tables.constants.push((
        home,
        "@@toStringTag",
        Constant::Text("console"),
        renderer_js::store::CONFIGURABLE,
    ));
}
