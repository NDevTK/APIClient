//! What a window says of the browser and the machine: HTML §8.11 System state and capabilities, and the Console standard's
//! namespace.

use crate::member::{Built, does};
use crate::platform;
use renderer_heap::{List, Value};
use renderer_idl::Home;
use renderer_js::builtins::{self, Call, Constant, Made, Native, Role, Run, Stop, Tables};
use renderer_js::object::{Class, ObjectValue};
use renderer_js::realm::Intrinsic;
use renderer_js::store::{HIDDEN, PLAIN};

/// The texts of a Navigator, as Chrome 159 on Linux has them.
///
/// Residual: they are to be those of the machine the person sits at, and what the host sends with each request. The message that
/// begins a document brings them; until then every page meets this one browser.
const TEXTS: [(&str, &str); 11] = [
    ("appCodeName", "Mozilla"),
    ("appName", "Netscape"),
    (
        "appVersion",
        "5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36",
    ),
    ("language", "en-US"),
    ("platform", "Linux x86_64"),
    ("product", "Gecko"),
    ("productSub", "20030107"),
    (
        "userAgent",
        "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36",
    ),
    ("vendor", "Google Inc."),
    ("vendorSub", ""),
    ("languages", "en-US en"),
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
    "appVersion",
    "language",
    "platform",
    "product",
    "productSub",
    "userAgent",
    "vendor",
    "vendorSub",
];

pub const NAVIGATOR: &[Built] = &[
    does("languages", |call| {
        let this = call.this.as_object().expect("checked by who calls");
        let key = platform::own_name(call.store(), "languages");
        if let Some(kept) = call.interpreter.own_name(call.mem, this, key) {
            return Ok(kept.value);
        }
        let all = TEXTS.iter().find(|of| of.0 == "languages");
        let all = all.expect("a text of the table").1.split(' ');
        let all: Vec<Value> = all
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

/// CSSOM View §4 and §5: the sizes of the page's window and of the screen, in CSS pixels.
///
/// Residual: a window of one size, which nothing resizes or scrolls. The message that begins a document brings the person's; until
/// then every page is laid out for this one, and a path never takes the arm of another width.
pub const VIEW: [u32; 2] = [1280, 720];
const OUTER: [u32; 2] = [1280, 807];
pub const SCREEN_SIZE: [u32; 2] = [1920, 1080];

const fn pixels<const N: u32>(name: &'static str) -> Built {
    does(name, |_| Ok(Value::int(N as i32)))
}

pub const VIEWS: &[Built] = &[
    pixels::<{ VIEW[0] }>("innerWidth"),
    pixels::<{ VIEW[1] }>("innerHeight"),
    pixels::<{ OUTER[0] }>("outerWidth"),
    pixels::<{ OUTER[1] }>("outerHeight"),
    pixels::<1>("devicePixelRatio"),
    pixels::<0>("screenX"),
    pixels::<0>("screenY"),
    pixels::<0>("screenLeft"),
    pixels::<0>("screenTop"),
    pixels::<0>("scrollX"),
    pixels::<0>("scrollY"),
    pixels::<0>("pageXOffset"),
    pixels::<0>("pageYOffset"),
    does("screen", |call| {
        platform::same(call, "screen", Home::Screen)
    }),
];

pub const SCREEN: &[Built] = &[
    pixels::<{ SCREEN_SIZE[0] }>("width"),
    pixels::<{ SCREEN_SIZE[1] }>("height"),
    pixels::<{ SCREEN_SIZE[0] }>("availWidth"),
    pixels::<{ SCREEN_SIZE[1] }>("availHeight"),
    pixels::<24>("colorDepth"),
    pixels::<24>("pixelDepth"),
];

fn is_hidden(call: &Call<'_, '_>) -> bool {
    let window = crate::window::window(call.interpreter, call.mem);
    call.mem.get(window).is_hidden != 0
}

/// What a document says of the person before it: HTML §6.2 Page visibility and §6.6.6 hasFocus(), of a page that is looked at.
pub const DOCUMENT: &[Built] = &[
    does("hidden", |call| Ok(Value::boolean(is_hidden(call)))),
    does("visibilityState", |call| {
        let state = if is_hidden(call) { "hidden" } else { "visible" };
        Ok(Value::name(call.store().name(state).0))
    }),
    does("hasFocus", |_| Ok(Value::TRUE)),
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
