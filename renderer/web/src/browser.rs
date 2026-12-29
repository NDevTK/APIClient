//! What a page asks of the browser it is in and of the machine: HTML §7.2.2.5 Accessing browser interface elements,
//! User-Agent Client Hints §4, Device Memory, Network Information, Battery Status, Screen Orientation, Permissions, Storage §8, CSSOM View
//! §11 VisualViewport, and Navigation Timing's PerformanceNavigation.
//!
//! What no part of this browser measures is what a machine at rest says: power at the wall, a fast connection, no permission given.
//!
//! Residual. Not covered: a permission that a person gives. The next diff builds: the message for it, as `simple_dialog` has one, and the question that
//! the zone draws. Absence shows as: a page that asks where the person is and hears that it may not.

use crate::editing::clipboard_promise;
use crate::estimate::{self, To};
use crate::given::{Given, GivenText};
use crate::load_timing;
use crate::member::{Built, attribute, does, next_type_error, steps, type_error, web};
use crate::{
    ambient, auxiliary, exception, frames, media, notification, platform, root, tasks, window,
};
use csp::sandbox::Flags;
use renderer_heap::{List, Mem, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step, operands};
use renderer_js::object::{Class, ObjectValue, Row, tag};
use renderer_js::property::Key;
use renderer_js::realm::{Intrinsic, Realm, realm_value};
use renderer_js::store::{Name, PLAIN};
use renderer_js::text;

pub fn word(call: &Call<'_, '_>, word: &str) -> Value {
    Value::name(call.interpreter.store.name(word).0)
}

/// A promise that is kept with the value already.
pub fn kept(call: &mut Call<'_, '_>, value: Value) -> Result<Value, Stop> {
    let promise = call.interpreter.new_promise(call.mem);
    let given = operands([promise, value, Value::FALSE, promise]);
    Err(Stop::Run(web(call.interpreter.store).settled, given))
}

/// A promise that a task keeps with the value, as one of what another process says.
pub fn told(call: &mut Call<'_, '_>, value: Value) -> Value {
    let promise = call.interpreter.new_promise(call.mem);
    let given = [promise, value, Value::FALSE];
    tasks::queue(call.interpreter, call.mem, Machine::Settle, given);
    promise
}

/// A new object of script with these properties.
pub fn object(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    all: impl IntoIterator<Item = (&'static str, Value)>,
) -> Value {
    let above = interpreter.intrinsic(mem, Intrinsic::ObjectPrototype);
    let r = interpreter.object_of(mem, Class::Ordinary, above, &[]);
    for (name, value) in all {
        let key = Key::Name(interpreter.store.name(name));
        interpreter.define_own(mem, r, key, value, PLAIN);
    }
    Value::object(r)
}

/// HTML §7.2.2.5: each of the bars, which a popup has not.
pub const BAR: &[Built] = &[does("visible", |call| {
    let sizes = window::sizes(call.interpreter, call.mem);
    Ok(Value::boolean(!sizes.is_popup))
})];

macro_rules! bars {
    ($($name:literal,)*) => { &[$(does($name, |call| platform::same(call, $name, Home::BarProp)),)*] };
}

pub const BARS: &[Built] = bars![
    "locationbar",
    "menubar",
    "personalbar",
    "scrollbars",
    "statusbar",
    "toolbar",
];

pub const WINDOW: &[Built] = &[
    attribute(
        "opener",
        |call| {
            let own = frames::current(call.interpreter, call.mem);
            Ok(auxiliary::opener(call.interpreter, call.mem, own))
        },
        // Chrome 159 defines the property for null too (dom_window.cc, setOpenerForBindings).
        |call| {
            let (this, given) = (call.this_node(), call.given(0));
            if given == Value::NULL {
                auxiliary::disowns(call.interpreter, call.mem);
            }
            let key = Key::Name(call.interpreter.store.name("opener"));
            call.interpreter
                .define_own(call.mem, this, key, given, PLAIN);
            Ok(Value::UNDEFINED)
        },
    ),
    attribute(
        "status",
        |call| {
            let (this, name) = (call.this_node(), platform::own_name(call.store(), "status"));
            let kept = call.interpreter.own_name(call.mem, this, name);
            Ok(kept.map_or_else(|| word(call, ""), |kept| kept.value))
        },
        |call| {
            let (this, given) = (call.this_node(), call.given(0));
            let name = platform::own_name(call.store(), "status");
            if call.interpreter.own_name(call.mem, this, name).is_some() {
                call.interpreter.delete(call.mem, this, Key::Name(name));
            }
            platform::keep(call.interpreter, call.mem, this, name, given);
            Ok(Value::UNDEFINED)
        },
    ),
    does("origin", |call| {
        Ok(window::origin(call.interpreter, call.mem))
    }),
    does("isSecureContext", |call| {
        Ok(Value::boolean(window::is_secure(
            call.interpreter,
            call.mem,
        )))
    }),
    does("originAgentCluster", |_| Ok(Value::TRUE)),
    does("crossOriginIsolated", |call| {
        let is = window::is_isolated(call.interpreter, call.mem);
        Ok(Value::boolean(is))
    }),
    does("offscreenBuffering", |_| Ok(Value::TRUE)),
    does("styleMedia", |call| {
        platform::same(call, "styleMedia", Home::StyleMedia)
    }),
    does("external", |call| {
        platform::same(call, "external", Home::External)
    }),
    does("visualViewport", |call| {
        platform::same(call, "visualViewport", Home::VisualViewport)
    }),
];

pub const EXTERNAL: &[Built] = &[
    does("AddSearchProvider", |_| Ok(Value::UNDEFINED)),
    does("IsSearchProviderInstalled", |_| Ok(Value::UNDEFINED)),
];

pub const DOCUMENT: &[Built] = &[
    does("prerendering", |_| Ok(Value::FALSE)),
    does("wasDiscarded", |_| Ok(Value::FALSE)),
    // Picture-in-Picture §5.
    does("pictureInPictureEnabled", |_| Ok(Value::TRUE)),
    does("webkitHidden", ambient::hidden),
    does("webkitVisibilityState", ambient::visibility),
    // HTML §7.1.1.2: a page of Chrome 159 is in an agent cluster by its origin, where a domain that may be set changes nothing.
    attribute(
        "domain",
        |call| {
            let (interpreter, mem) = (&*call.interpreter, &*call.mem);
            Ok(match root::has_origin(interpreter, mem) {
                true => Value::name(interpreter.store.name(&window::host(interpreter, mem)).0),
                false => Value::name(Name::EMPTY.0),
            })
        },
        |call| {
            if call.this_node() != window::document(call.interpreter, call.mem) {
                let why = "A browsing context is required to set a domain.";
                return Err(exception::throw(call, "SecurityError", why));
            }
            if frames::flags(call.interpreter, call.mem) != Flags::NONE {
                let why = "Assignment is forbidden for sandboxed iframes.";
                return Err(exception::throw(call, "SecurityError", why));
            }
            let host = window::host(call.interpreter, call.mem);
            let given = call.text_of(0).expect("a DOMString").to_string();
            let is_part = host
                .strip_suffix(&given)
                .is_some_and(|rest| rest.is_empty() || !given.is_empty() && rest.ends_with('.'));
            if given.is_empty() {
                let why = "'' is an empty domain.";
                return Err(exception::throw(call, "SecurityError", why));
            }
            if !is_part {
                let why = format!("'{given}' is not a suffix of '{host}'.");
                return Err(exception::throw(call, "SecurityError", &why));
            }
            Ok(Value::UNDEFINED)
        },
    ),
];

pub const NAVIGATOR: &[Built] = &[
    does("userAgentData", |call| {
        platform::same(call, "userAgentData", Home::NavigatorUAData)
    }),
    does("deviceMemory", |_| Ok(Value::int(8))),
    does("doNotTrack", |_| Ok(Value::NULL)),
    does("globalPrivacyControl", |_| Ok(Value::FALSE)),
    does("connection", |call| {
        platform::same(call, "connection", Home::NetworkInformation)
    }),
    does("permissions", |call| {
        platform::same(call, "permissions", Home::Permissions)
    }),
    does("userActivation", |call| {
        platform::same(call, "userActivation", Home::UserActivation)
    }),
    does("storage", |call| {
        platform::same(call, "storage", Home::StorageManager)
    }),
    // CPU Performance §3: 2 of 4 tiers, as Chrome 159 says of a machine that it knows nothing of.
    does("cpuPerformance", |_| Ok(Value::int(2))),
    // Of an API that is no standard's any more: two objects of a class with no name in script.
    does("webkitTemporaryStorage", quota),
    does("webkitPersistentStorage", quota),
    does("getBattery", |call| {
        let this = call.this_node();
        let name = platform::own_name(call.store(), "battery");
        if let Some(kept) = call.interpreter.own_name(call.mem, this, name) {
            return Ok(kept.value);
        }
        let made = platform::make(
            call.interpreter,
            call.mem,
            Home::BatteryManager,
            Value::HOLE,
        );
        let promise = call.interpreter.new_promise(call.mem);
        platform::keep(call.interpreter, call.mem, this, name, promise);
        let given = operands([promise, Value::object(made), Value::FALSE, promise]);
        Err(Stop::Run(web(call.interpreter.store).settled, given))
    }),
];

fn quota(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    platform::same(call, "webkitTemporaryStorage", Home::DeprecatedStorageQuota)
}

/// The callbacks that `queryUsageAndQuota` and `requestQuota` are given.
pub const STORAGE_QUOTA: &[Built] = &[
    does("queryUsageAndQuota", |call| {
        let callback = call.given(0);
        estimate::asks(call.interpreter, call.mem, To::Callback(callback));
        Ok(Value::UNDEFINED)
    }),
    does("requestQuota", |call| {
        let (asked, callback) = (call.given(0), call.given(1));
        match callback {
            Value::HOLE => Ok(Value::UNDEFINED),
            callback => later(call, callback, &[asked]),
        }
    }),
];

/// Calls a callback of the page in a task of its own.
pub fn calls_with(interpreter: &Interpreter<'_>, mem: &mut Mem, callback: Value, given: &[Value]) {
    let given = List::default().extend(mem, given.iter().copied());
    let given = Row::value(Row::of(mem, given));
    let calls = web(interpreter.store).calls_back;
    tasks::queue(interpreter, mem, calls, [callback, given]);
}

fn later(call: &mut Call<'_, '_>, callback: Value, given: &[Value]) -> Result<Value, Stop> {
    calls_with(call.interpreter, call.mem, callback, given);
    Ok(Value::UNDEFINED)
}

/// The task that calls the callback in `A` with the values of the `Row` in `B`, and reports what it throws.
pub fn calls_back(s: &mut Step<'_, '_>) -> Next {
    const THREW: i32 = 2;
    match s.stage() {
        0 => {
            s.catch_at(THREW);
            let given: Vec<Value> = s.mem.get(s.row(B)).cells.iter(s.mem).collect();
            s.call(s.at(A), Value::UNDEFINED, &given, OWN, 1)
        }
        THREW => {
            let error = s.caught();
            s.run_last(web(s.interpreter.store).report, [error])
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// CSSOM View's `styleMedia`, which no standard has any more.
pub const STYLE_MEDIA: &[Built] = &[
    does("type", |call| Ok(word(call, "screen"))),
    does("matchMedium", |call| {
        let Some(query) = call.text_of(0) else {
            return Ok(Value::FALSE);
        };
        let matches = media::matches(call.interpreter, call.mem, &query);
        Ok(Value::boolean(matches))
    }),
];

pub const BATTERY: &[Built] = &[
    does("charging", |_| Ok(Value::TRUE)),
    does("chargingTime", |_| Ok(Value::int(0))),
    does("dischargingTime", |_| Ok(Value::number(f64::INFINITY))),
    does("level", |_| Ok(Value::int(1))),
];

pub const CONNECTION: &[Built] = &[
    does("effectiveType", |call| Ok(word(call, "4g"))),
    does("rtt", |_| Ok(Value::int(50))),
    does("downlink", |_| Ok(Value::int(10))),
    does("saveData", |_| Ok(Value::FALSE)),
];

/// HTML §6.4.1 "sticky activation" and "transient activation".
pub const ACTIVATION: &[Built] = &[
    does("hasBeenActive", |call| {
        let is_touched = window::is_touched(call.interpreter, call.mem);
        Ok(Value::boolean(is_touched))
    }),
    does("isActive", |call| {
        let is_active = window::is_active(call.interpreter, call.mem);
        Ok(Value::boolean(is_active))
    }),
];

/// Whether the document has a storage key.
fn has_storage(call: &mut Call<'_, '_>) -> Result<(), Stop> {
    if root::has_origin(call.interpreter, call.mem) {
        return Ok(());
    }
    Err(type_error(
        call,
        "The operation is not supported in this context.",
    ))
}

pub const STORAGE: &[Built] = &[
    does("persisted", |call| {
        has_storage(call)?;
        kept(call, Value::FALSE)
    }),
    does("persist", |call| {
        has_storage(call)?;
        kept(call, Value::FALSE)
    }),
    does("estimate", |call| {
        has_storage(call)?;
        let promise = call.interpreter.new_promise(call.mem);
        estimate::asks(call.interpreter, call.mem, To::Promise(promise));
        Ok(promise)
    }),
];

pub const SCREEN: &[Built] = &[
    does("availLeft", |_| Ok(Value::int(0))),
    does("availTop", |_| Ok(Value::int(0))),
    does("isExtended", |_| Ok(Value::FALSE)),
    does("orientation", |call| {
        platform::same(call, "orientation", Home::ScreenOrientation)
    }),
];

pub const ORIENTATION: &[Built] = &[
    does("type", |call| Ok(word(call, "landscape-primary"))),
    does("angle", |_| Ok(Value::int(0))),
    does("lock", |call| {
        if !frames::flags(call.interpreter, call.mem).may_lock_orientation() {
            let why = "The window is sandboxed and lacks the 'allow-orientation-lock' flag.";
            return Err(exception::throw(call, "SecurityError", why));
        }
        let why = "screen.orientation.lock() is not available on this device.";
        let error = exception::object(call.interpreter, call.mem, "NotSupportedError", why);
        Err(Stop::Throw(Value::object(error)))
    }),
    does("unlock", |_| Ok(Value::UNDEFINED)),
];

pub const PERFORMANCE: &[Built] = &[
    does("memory", |call| {
        platform::same(call, "memory", Home::MemoryInfo)
    }),
    does("navigation", |call| {
        platform::same(call, "navigation", Home::PerformanceNavigation)
    }),
];

/// The numbers are those of Chrome 159 for an empty page on a machine of 64 bits: what a page holds here is no measure a path may read.
pub const MEMORY: &[Built] = &[
    does("jsHeapSizeLimit", |_| Ok(Value::number(4_395_630_592.0))),
    does("totalJSHeapSize", |_| Ok(Value::int(1_841_418))),
    does("usedJSHeapSize", |_| Ok(Value::int(827_782))),
];

pub const NAVIGATION: &[Built] = &[
    does("type", |call| {
        Ok(load_timing::navigation(call.interpreter, call.mem)[0])
    }),
    does("redirectCount", |call| {
        Ok(load_timing::navigation(call.interpreter, call.mem)[1])
    }),
    does("toJSON", |call| {
        let [kind, count] = load_timing::navigation(call.interpreter, call.mem);
        let all = [("type", kind), ("redirectCount", count)];
        Ok(object(call.interpreter, call.mem, all))
    }),
];

/// What a page may do without a person having said so: the names of Permissions §9 that Chrome 159 knows on a machine without a person at it,
/// the name that its PermissionStatus gives, and the state.
const PERMISSIONS: [(&str, &str, &str); 32] = [
    ("accelerometer", "sensors", "granted"),
    ("background-fetch", "background_fetch", "granted"),
    ("background-sync", "background_sync", "granted"),
    ("camera", "video_capture", "prompt"),
    (
        "captured-surface-control",
        "captured-surface-control",
        "prompt",
    ),
    ("clipboard-read", "clipboard_read", "prompt"),
    ("clipboard-write", "clipboard_write", "granted"),
    ("display-capture", "display_capture", "prompt"),
    ("geolocation", "geolocation", "prompt"),
    ("gyroscope", "sensors", "granted"),
    ("idle-detection", "idle_detection", "prompt"),
    ("keyboard-lock", "keyboard-lock", "granted"),
    ("local-fonts", "local_fonts", "prompt"),
    ("local-network", "local-network", "prompt"),
    ("local-network-access", "local-network-access", "prompt"),
    ("loopback-network", "loopback-network", "prompt"),
    ("magnetometer", "sensors", "granted"),
    ("microphone", "audio_capture", "prompt"),
    ("midi", "midi", "prompt"),
    ("notifications", "notifications", "prompt"),
    ("payment-handler", "payment_handler", "granted"),
    (
        "periodic-background-sync",
        "periodic_background_sync",
        "denied",
    ),
    ("persistent-storage", "durable_storage", "prompt"),
    ("pointer-lock", "pointer-lock", "granted"),
    ("push", "notifications", "prompt"),
    ("screen-wake-lock", "screen_wake_lock", "granted"),
    ("storage-access", "storage-access", "granted"),
    ("web-app-installation", "web-app-installation", "prompt"),
    ("window-management", "window-management", "prompt"),
    // Those that Chrome 159 knows and does not have: why stands in the last place.
    (
        "ambient-light-sensor",
        "",
        "GenericSensorExtraClasses flag is not enabled.",
    ),
    ("nfc", "", "Web NFC is not enabled."),
    (
        "speaker-selection",
        "",
        "The Speaker Selection API is not enabled.",
    ),
];

pub const PERMISSION_LIST: &[Built] = &[steps("query", 2, query)];

/// Permissions §6.2.1 query ( permissionDesc ).
fn query(s: &mut Step<'_, '_>) -> Next {
    const NAME: usize = OWN;
    const ONLY: usize = OWN + 1;
    const READ: i32 = 1;
    const CONVERTED: i32 = 2;
    const ALONE: i32 = 3;
    const STATED: i32 = 4;
    let store = s.interpreter.store;
    let given = s.given(0);
    let member = |name: &str| Key::Name(store.name(name));
    match s.stage() {
        0 => return s.get(given, member("name"), NAME, READ),
        READ => {
            if s.at(NAME) == Value::UNDEFINED {
                let why = "Failed to read the 'name' property from 'PermissionDescriptor': Required member is undefined.";
                return next_type_error(s, why);
            }
            let context = Value::int(web(store).context_of(store, s.mem, s.object(A)));
            let to = Value::int(renderer_idl::TEXT.into());
            let given = [s.at(NAME), to, context];
            return s.run(web(store).convert, given, NAME, CONVERTED);
        }
        _ => {}
    }
    let name = text::whole(store, s.mem, s.at(NAME)).to_string();
    let Some((_, called, state)) = PERMISSIONS.iter().find(|of| of.0 == name) else {
        let why = format!(
            "Failed to read the 'name' property from 'PermissionDescriptor': The provided value '{name}' is not a valid enum value of type PermissionName."
        );
        return next_type_error(s, &why);
    };
    if called.is_empty() {
        return next_type_error(s, state);
    }
    if name == "push" && s.stage() != STATED {
        if s.stage() == CONVERTED {
            return s.get(given, member("userVisibleOnly"), ONLY, ALONE);
        }
        if !renderer_js::need!(s.truth(s.at(ONLY))) {
            let why = "Push Permission without userVisibleOnly:true isn't supported yet.";
            return exception::next(s, "NotSupportedError", why);
        }
    }
    let asked = clipboard_promise::state(s.interpreter, s.mem, &name);
    let word = |of: &str| Value::name(store.name(of).0);
    let state = match &name[..] {
        "push" | "notifications" if s.stage() != STATED => {
            return notification::reads_state(s, ONLY, STATED);
        }
        // Notifications §3.4 has another word for a person who said nothing.
        "push" | "notifications" => match renderer_js::need!(notification::is_open(s, ONLY)) {
            true => word("prompt"),
            false => s.at(ONLY),
        },
        _ => word(asked.unwrap_or(state)),
    };
    let state = [word(called), state];
    let state = List::default().extend(s.mem, state);
    let state = Row::value(Row::of(s.mem, state));
    let made = platform::make(s.interpreter, s.mem, Home::PermissionStatus, state);
    if asked.is_some() {
        let of = [Value::object(made), realm_value(s.interpreter.realm)];
        let of = List::default().extend(s.mem, of);
        let of = Row::value(Row::of(s.mem, of));
        let leave = clipboard_promise::leave(s.interpreter, s.mem);
        let all = std::mem::take(&mut s.mem.edit(leave).statuses);
        let all = all.push(s.mem, of);
        s.mem.edit(leave).statuses = all;
    }
    let promise = s.interpreter.new_promise(s.mem);
    let given = [promise, Value::object(made), Value::FALSE, promise];
    s.run_last(web(store).settled, given)
}

/// §6.2 "PermissionStatus update steps", of those of what a site asks the person for.
pub fn permission_changed(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let leave = clipboard_promise::leave(interpreter, mem);
    let all = *mem.get(leave).statuses;
    for at in 0..all.len() {
        let of = *mem
            .get(Row::at(all.get(mem, at).expect("one of them")))
            .cells;
        let [made, realm] = [0, 1].map(|at| of.get(mem, at).expect("an object and a realm"));
        let realm = realm.as_handle::<{ tag::STATE }, Realm>();
        frames::within(
            interpreter,
            mem,
            realm.expect("`query` gave it"),
            |interpreter, mem| {
                let r = made.as_object().expect("a PermissionStatus");
                let cells = *mem.get(Row::at(platform::state(mem, r))).cells;
                let called = cells.get(mem, 0).expect("its name");
                let called = text::whole(interpreter.store, mem, called).to_string();
                let own = PERMISSIONS.iter().find(|of| of.1 == called);
                let (name, ..) = own.expect("`query` found it");
                let now = clipboard_promise::state(interpreter, mem, name);
                let now = now.expect("one that a site asks for");
                let now = Value::name(interpreter.store.name(now).0);
                if cells.get(mem, 1) != Some(now) {
                    cells.set(mem, 1, now);
                    let change = Value::name(interpreter.store.name("change").0);
                    let given = [made, change];
                    tasks::queue(interpreter, mem, web(interpreter.store).fire, given);
                }
            },
        );
    }
}

fn part_of_state(call: &Call<'_, '_>, i: u32) -> Result<Value, Stop> {
    let cells = *call
        .mem
        .get(Row::at(platform::state(call.mem, call.this_node())))
        .cells;
    Ok(cells.get(call.mem, i).expect("a name and a state"))
}

pub const PERMISSION: &[Built] = &[
    does("name", |call| part_of_state(call, 0)),
    does("state", |call| part_of_state(call, 1)),
];

/// The cells of `Window::hints`, behind which the brands are: name, version and full version of each.
mod hint {
    pub const PLATFORM: u32 = 0;
    pub const PLATFORM_VERSION: u32 = 1;
    pub const ARCHITECTURE: u32 = 2;
    pub const BITNESS: u32 = 3;
    pub const MODEL: u32 = 4;
    pub const FORM_FACTORS: u32 = 5;
    pub const FULL_VERSION: u32 = 6;
    pub const MOBILE: u32 = 7;
    pub const WOW64: u32 = 8;
    pub const BRANDS: u32 = 9;
}

/// What a window keeps of the visit's hints.
pub fn hints(interpreter: &Interpreter<'_>, mem: &mut Mem, of: &crate::visit::Hints<'_>) -> Value {
    let name = |text: &str| Value::name(interpreter.store.name(text).0);
    let mut all = vec![
        name(of.platform),
        name(of.platform_version),
        name(of.architecture),
        name(of.bitness),
        name(of.model),
        name(of.form_factors),
        name(of.full_version),
        Value::boolean(of.mobile),
        Value::boolean(of.wow64),
    ];
    all.extend(of.brands.iter().flatten().map(|text| name(text)));
    let all = List::default().extend(mem, all);
    Row::value(Row::of(mem, all))
}

fn hint(call: &Call<'_, '_>, i: u32) -> Value {
    let window = window::window(call.interpreter, call.mem);
    let cells = *call.mem.get(Row::at(call.mem.get(window).hints)).cells;
    cells.get(call.mem, i).expect("a hint of the visit")
}

/// The brands with their versions, or with their full versions.
fn brands(call: &mut Call<'_, '_>, is_full: bool) -> Value {
    let window = window::window(call.interpreter, call.mem);
    let count = call
        .mem
        .get(Row::at(call.mem.get(window).hints))
        .cells
        .len();
    let mut all = Vec::new();
    for i in (hint::BRANDS..count).step_by(3) {
        let version = hint(call, i + if is_full { 2 } else { 1 });
        let brand = [("brand", hint(call, i)), ("version", version)];
        all.push(object(call.interpreter, call.mem, brand));
    }
    let all = List::default().extend(call.mem, all);
    call.interpreter.array(call.mem, all)
}

pub const HINTS: &[Built] = &[
    does("brands", |call| {
        let all = brands(call, false);
        let r = all.as_object().expect("an array");
        call.interpreter.restrict(call.mem, r, true);
        Ok(all)
    }),
    does("mobile", |call| Ok(hint(call, hint::MOBILE))),
    does("platform", |call| Ok(hint(call, hint::PLATFORM))),
    does("toJSON", |call| {
        let all = asked(call, &[]);
        Ok(object(call.interpreter, call.mem, all))
    }),
    does("getHighEntropyValues", |call| {
        let names = *call.mem.get(Row::at(call.given(0))).cells;
        let names = (0..names.len()).filter_map(|i| names.get(call.mem, i));
        let text = |v| text::whole(call.interpreter.store, call.mem, v).to_string();
        let names: Vec<String> = names.map(text).collect();
        let all = asked(call, &names);
        let all = object(call.interpreter, call.mem, all);
        kept(call, all)
    }),
];

/// The hints that are there without asking, and those of these names, in the order of the dictionary UADataValues.
fn asked(call: &mut Call<'_, '_>, names: &[String]) -> Vec<(&'static str, Value)> {
    const ALL: [(&str, u32); 11] = [
        ("architecture", hint::ARCHITECTURE),
        ("bitness", hint::BITNESS),
        ("brands", hint::BRANDS),
        ("formFactors", hint::FORM_FACTORS),
        ("fullVersionList", hint::BRANDS),
        ("mobile", hint::MOBILE),
        ("model", hint::MODEL),
        ("platform", hint::PLATFORM),
        ("platformVersion", hint::PLATFORM_VERSION),
        ("uaFullVersion", hint::FULL_VERSION),
        ("wow64", hint::WOW64),
    ];
    let mut all = Vec::new();
    for (name, i) in ALL {
        let is_free = matches!(name, "brands" | "mobile" | "platform");
        if !is_free && !names.iter().any(|of| of == name) {
            continue;
        }
        let value = match name {
            "brands" | "fullVersionList" => brands(call, name != "brands"),
            "formFactors" => {
                let of = text::whole(call.interpreter.store, call.mem, hint(call, i)).to_string();
                let of: Vec<Value> = of.split(' ').map(|of| word(call, of)).collect();
                let of = List::default().extend(call.mem, of);
                call.interpreter.array(call.mem, of)
            }
            _ => hint(call, i),
        };
        all.push((name, value));
    }
    all
}
