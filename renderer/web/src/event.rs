//! DOM §2.2 Interface Event and the interfaces that inherit from it. One whose attributes are all members of the dictionary that
//! its constructor takes has no code of its own: a member's value is the attribute's.

use crate::browser;
use crate::convert;
use crate::given::Given;
use crate::member::{Built, NEW, attribute, does, web};
use crate::platform;
use renderer_heap::{Cells, List, Mem, Ref, Value, record};
use renderer_idl::{Dictionary, Home, Interface, TYPES, Type, What};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, ObjectValue, Row, tag};
use renderer_js::store::Name;

/// What an event is or had done to it, a bit each.
pub mod flag {
    pub const STOPPED: u16 = 1;
    pub const STOPPED_NOW: u16 = 1 << 1;
    pub const CANCELED: u16 = 1 << 2;
    pub const PASSIVE: u16 = 1 << 3;
    pub const COMPOSED: u16 = 1 << 4;
    pub const DISPATCHED: u16 = 1 << 5;
    pub const BUBBLES: u16 = 1 << 6;
    pub const CANCELABLE: u16 = 1 << 7;
    pub const TRUSTED: u16 = 1 << 8;
    /// Made by createEvent() and not given a type yet: the "initialized flag" turned round.
    pub const BARE: u16 = 1 << 9;
    /// DOM §2.10 "legacyOutputDidListenersThrowFlag": a callback threw.
    pub const THREW: u16 = 1 << 10;
}

/// The values of one item of an event's path: the invocation target, the shadow-adjusted target or null, the related target or a hole
/// for an event without one, and the bits of `closed`.
pub const ITEM: u32 = 4;

/// DOM §2.9 "root-of-closed-tree" and "slot-in-closed-tree".
pub mod closed {
    pub const ROOT: i32 = 1;
    pub const SLOT: i32 = 2;
}

record! {
    /// What an event object keeps.
    pub struct Occurrence = 23 {
        pub flags: u16,
        pub phase: u32,
        /// The type, a name of the store.
        pub kind: Value,
        pub target: Value,
        pub current: Value,
        /// The members of the dictionary it was made of, by `convert::fields`' order.
        fields: Ref<Row>,
        pub path: List<Value>,
        /// Milliseconds since the page's time began.
        pub time: f64,
    }
}

pub fn of(mem: &Mem, r: Ref<Object>) -> Ref<Occurrence> {
    let state = platform::state(mem, r).as_handle::<{ tag::STATE }, _>();
    state.expect("an event has its state")
}

fn this(call: &Call<'_, '_>) -> Ref<Occurrence> {
    let this = call.this.as_object();
    of(
        call.mem,
        this.expect("`this` is checked before an algorithm runs"),
    )
}

fn has(call: &Call<'_, '_>, flag: u16) -> Result<Value, Stop> {
    Ok(Value::boolean(call.mem.get(this(call)).flags & flag != 0))
}

fn raise(call: &mut Call<'_, '_>, flags: u16) -> Result<Value, Stop> {
    let this = this(call);
    call.mem.edit(this).flags |= flags;
    Ok(Value::UNDEFINED)
}

/// DOM §2.2 "set the canceled flag".
pub fn cancel(mem: &mut Mem, r: Ref<Occurrence>) {
    let flags = mem.get(r).flags;
    if flags & flag::CANCELABLE != 0 && flags & flag::PASSIVE == 0 {
        mem.edit(r).flags |= flag::CANCELED;
    }
}

fn prevent(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let this = this(call);
    cancel(call.mem, this);
    Ok(Value::UNDEFINED)
}

fn target(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    Ok(call.mem.get(this(call)).target)
}

/// The dictionary that the constructor of an event's interface takes.
pub fn dictionary(interface: &Interface) -> Option<&'static Dictionary> {
    let (taken, _) = interface.constructors.first()?.get(1)?;
    match TYPES[*taken as usize] {
        Type::Fields(of) => Some(of),
        _ => None,
    }
}

/// The dictionary whose members an event of the interface keeps, but for one that has those of any event.
fn own_fields(home: Home) -> Option<&'static Dictionary> {
    // No script constructs a TextEvent, which has what a CompositionEvent has.
    let is_text = home == Home::TextEvent;
    let home = if is_text {
        Home::CompositionEvent
    } else {
        home
    };
    dictionary(home.interface())
}

fn made_of(home: Home) -> &'static Dictionary {
    let of = own_fields(home).or_else(|| dictionary(Home::Event.interface()));
    of.expect("an event's constructor takes a dictionary")
}

/// Where a BeforeUnloadEvent keeps its `returnValue`: HTML §7.5.9.2.
const RETURN_VALUE: u32 = 3;

pub fn return_value(mem: &Mem, r: Ref<Object>) -> Value {
    let cells = *mem.get(mem.get(of(mem, r)).fields).cells;
    let value = cells.get(mem, RETURN_VALUE);
    value.expect("the event is a BeforeUnloadEvent")
}

pub fn set_return_value(mem: &mut Mem, r: Ref<Object>, value: Value) {
    let cells = *mem.get(mem.get(of(mem, r)).fields).cells;
    cells.set(mem, RETURN_VALUE, value);
}

pub const BEFORE_UNLOAD: &[Built] = &[attribute(
    "returnValue",
    |call| Ok(return_value(call.mem, call.this_node())),
    |call| {
        let (this, given) = (call.this_node(), call.given(0));
        set_return_value(call.mem, this, given);
        Ok(Value::UNDEFINED)
    },
)];

/// The place of the attribute among the members of the dictionary, if its value is that member's.
pub fn field(home: Home, name: &str) -> Option<u32> {
    if home == Home::Event || !home.is(Home::Event) {
        return None;
    }
    let mut fields = convert::fields(own_fields(home)?);
    let place = fields.position(|field| field.0 == name);
    place.map(|place| place as u32)
}

/// Whether the interface is one of an event, whose every member is a member of its dictionary.
pub fn is_whole(home: Home) -> bool {
    let is_field = |name| field(home, name).is_some();
    let members = home.interface().members;
    home != Home::Event
        && home.is(Home::Event)
        && dictionary(home.interface()).is_some()
        && members
            .iter()
            .all(|member| matches!(member.what, What::Attribute(..)) && is_field(member.name))
}

/// The list at this place of the dictionary, as the constructor was given it.
pub fn list(call: &Call<'_, '_>, place: u32) -> Cells<Value> {
    let fields = *call.mem.get(call.mem.get(this(call)).fields).cells;
    let list = fields
        .get(call.mem, place)
        .and_then(|v| v.as_handle::<{ tag::STATE }, Row>());
    list.map_or(Cells::default(), |list| *call.mem.get(list).cells)
}

/// The attribute at this place of the dictionary. A list becomes a frozen array when it is first asked for.
pub fn get(call: &mut Call<'_, '_>, place: u32) -> Value {
    let fields = *call.mem.get(call.mem.get(this(call)).fields).cells;
    // A list that nobody gave is one without items.
    let is_list = || {
        let home = platform::interface_of(call.interpreter.store, call.mem, call.this_node());
        let of = convert::fields(made_of(home.expect("an event"))).nth(place as usize);
        of.is_some_and(|(_, to, _)| matches!(TYPES[*to as usize], Type::Sequence(_)))
    };
    let given = match fields.get(call.mem, place) {
        Some(Value::HOLE) if is_list() => Some(Row::value(Row::of(call.mem, List::default()))),
        given => given,
    };
    match given {
        Some(Value::HOLE) | None => Value::UNDEFINED,
        Some(v) => {
            let Some(list) = v.as_handle::<{ tag::STATE }, Row>() else {
                return v;
            };
            let list = *call.mem.get(list).cells;
            let all: Vec<Value> = list.iter(call.mem).collect();
            let all: Vec<Value> = all.into_iter().map(|v| shown(call, place, v)).collect();
            let list = List::default().extend(call.mem, all);
            let array = call.interpreter.array(call.mem, list);
            let r = array.as_object().expect("an array");
            call.interpreter.restrict(call.mem, r, true);
            fields.set(call.mem, place, array);
            array
        }
    }
}

/// The member of the dictionary as an object of the interface, whose state is the `Row` that was given. Of what was not given it is null, or
/// with `or_empty` an object of no items.
pub fn object_of(
    call: &mut Call<'_, '_>,
    home: Home,
    name: &str,
    of: Home,
    or_empty: bool,
) -> Value {
    let r = call.this_node();
    let given = member(call.mem, r, home, name);
    let row = match given.as_handle::<{ tag::STATE }, Row>() {
        Some(row) => row,
        None if given == Value::UNDEFINED && or_empty => Row::of(call.mem, List::default()),
        None if given == Value::UNDEFINED => return Value::NULL,
        None => return given,
    };
    let made = platform::make(call.interpreter, call.mem, of, Row::value(row));
    set_member(call.mem, r, home, name, Value::object(made));
    Value::object(made)
}

/// Web IDL §3.2.17 Dictionary types: an item of the list at this place of the dictionary as a script gets it.
fn shown(call: &mut Call<'_, '_>, place: u32, item: Value) -> Value {
    let Some(given) = item.as_handle::<{ tag::STATE }, Row>() else {
        return item;
    };
    let home = platform::interface_of(call.interpreter.store, call.mem, call.this_node());
    let of = convert::fields(made_of(home.expect("an event"))).nth(place as usize);
    let list = of.map(|(_, to, _)| TYPES[*to as usize]);
    let of = match list {
        Some(Type::Sequence(of) | Type::Frozen(of)) => TYPES[of as usize],
        _ => unreachable!("only a list has items"),
    };
    let Type::Fields(of) = of else {
        unreachable!("a script gives no other item that is a row");
    };
    let cells: Vec<Value> = call.mem.get(given).cells.iter(call.mem).collect();
    let all = convert::fields(of).zip(cells).map(|(of, v)| (of.0, v));
    let all = all.filter(|(_, v)| *v != Value::HOLE);
    browser::object(call.interpreter, call.mem, all)
}

/// Puts what an `init` method was given behind its third argument into the members of these names, but for one of no name.
pub fn fill(call: &mut Call<'_, '_>, home: Home, names: &[&str]) -> Result<Value, Stop> {
    if initialize(call) {
        let cells = *call.mem.get(call.mem.get(this(call)).fields).cells;
        for (i, name) in names
            .iter()
            .enumerate()
            .filter(|(_, name)| !name.is_empty())
        {
            let place = field(home, name).expect("a member of its dictionary");
            cells.set(call.mem, place, call.given(i + 3));
        }
    }
    Ok(Value::UNDEFINED)
}

/// The value of a member by its name, of an event of this interface.
pub fn member(mem: &Mem, r: Ref<Object>, home: Home, name: &str) -> Value {
    let place = field(home, name).expect("a member of its dictionary");
    let fields = *mem.get(mem.get(of(mem, r)).fields).cells;
    match fields.get(mem, place) {
        Some(Value::HOLE) | None => Value::UNDEFINED,
        Some(v) => v,
    }
}

/// DOM §2.5 "inner event creation steps", with the type.
fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    home: Home,
    kind: Value,
    fields: Value,
) -> Ref<Object> {
    let time = crate::performance::now(interpreter, mem);
    let fields = Row::at(fields);
    let mut flags = 0;
    let of = made_of(home);
    let cells = *mem.get(fields).cells;
    for (place, (name, ..)) in convert::fields(of).enumerate() {
        let flag = match *name {
            "bubbles" => flag::BUBBLES,
            "cancelable" => flag::CANCELABLE,
            "composed" => flag::COMPOSED,
            _ => continue,
        };
        if cells.get(mem, place as u32) == Some(Value::TRUE) {
            flags |= flag;
        }
    }
    let (r, new) = mem.make::<Occurrence>(0);
    (new.flags, new.kind, new.fields, new.time) = (flags, kind, fields, time);
    (new.target, new.current) = (Value::NULL, Value::NULL);
    let state = Value::handle::<{ tag::STATE }, _>(r);
    platform::make(interpreter, mem, home, state)
}

/// Gives the attribute of a member of the dictionary another value.
pub fn set_member(mem: &mut Mem, r: Ref<Object>, home: Home, name: &str, value: Value) {
    let place = field(home, name).expect("a member of its dictionary");
    let cells = *mem.get(mem.get(of(mem, r)).fields).cells;
    cells.set(mem, place, value);
}

/// Keeps something of an event behind the members of its dictionary: `behind`.
pub fn put_behind(mem: &mut Mem, r: Ref<Object>, home: Home, value: Value) {
    let row = mem.get(of(mem, r)).fields;
    let cells = *mem.get(row).cells;
    debug_assert_eq!(
        cells.len() as usize,
        convert::fields(made_of(home)).count(),
        "it stands behind the members"
    );
    mem.edit(row).cells = std::mem::take(&mut mem.edit(row).cells).push(mem, value);
}

pub fn behind(mem: &Mem, r: Ref<Object>, home: Home) -> Value {
    behind_if(mem, r, home).expect("it was put there")
}

/// The same, or none where nothing was.
pub fn behind_if(mem: &Mem, r: Ref<Object>, home: Home) -> Option<Value> {
    let cells = *mem.get(mem.get(of(mem, r)).fields).cells;
    cells.get(mem, convert::fields(made_of(home)).count() as u32)
}

pub fn flags(mem: &Mem, r: Ref<Object>) -> u16 {
    mem.get(of(mem, r)).flags
}

/// Sets the canceled flag of an event that is being dispatched, whatever it was made with.
pub fn stops(mem: &mut Mem, r: Ref<Object>) {
    let r = of(mem, r);
    if mem.get(r).flags & flag::DISPATCHED != 0 {
        mem.edit(r).flags |= flag::CANCELED;
    }
}

/// DOM §2.5 "create an event", with its type, the flags and the members that are not as the dictionary has them.
pub fn create(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    home: Home,
    kind: &str,
    flags: u16,
    given: &[(&str, Value)],
) -> Ref<Object> {
    let store = interpreter.store;
    let dictionary = made_of(home);
    let mut cells = List::default();
    for (name, to, how) in convert::fields(dictionary) {
        let value = given.iter().find(|given| given.0 == *name);
        let value = match value {
            Some((_, value)) => *value,
            None => convert::default(store, mem, *to, *how),
        };
        cells = cells.push(mem, value);
    }
    if home == Home::BeforeUnloadEvent {
        debug_assert_eq!(
            cells.len(),
            RETURN_VALUE,
            "its value stands behind the members"
        );
        cells = cells.push(mem, Value::name(Name::EMPTY.0));
    }
    let fields = Row::value(Row::of(mem, cells));
    let kind = Value::name(store.name(kind).0);
    let r = make(interpreter, mem, home, kind, fields);
    let state = of(mem, r);
    mem.edit(state).flags |= flags | flag::TRUSTED;
    let acted = mem.get(crate::vitals::of(interpreter, mem)).acted;
    let is_of_hand = [Home::MouseEvent, Home::KeyboardEvent, Home::TouchEvent]
        .iter()
        .any(|of| home.is(*of));
    if acted != 0.0 && is_of_hand {
        mem.edit(state).time = acted;
    }
    r
}

/// DOM §4.5 "createEvent(interface)": an event of the interface that this name in lower case is one of, with no type yet, or none.
pub fn create_bare(call: &mut Call<'_, '_>, name: &str) -> Option<Ref<Object>> {
    let home = match name {
        "beforeunloadevent" => Home::BeforeUnloadEvent,
        "compositionevent" => Home::CompositionEvent,
        "customevent" => Home::CustomEvent,
        "devicemotionevent" => Home::DeviceMotionEvent,
        "deviceorientationevent" => Home::DeviceOrientationEvent,
        "dragevent" => Home::DragEvent,
        "event" | "events" | "htmlevents" | "svgevents" => Home::Event,
        "focusevent" => Home::FocusEvent,
        "hashchangeevent" => Home::HashChangeEvent,
        "keyboardevent" => Home::KeyboardEvent,
        "messageevent" => Home::MessageEvent,
        "mouseevent" | "mouseevents" => Home::MouseEvent,
        "storageevent" => Home::StorageEvent,
        "textevent" => Home::TextEvent,
        "uievent" | "uievents" => Home::UIEvent,
        // A TouchEvent only where the machine has a screen that is touched.
        _ => return None,
    };
    let r = create(call.interpreter, call.mem, home, "", 0, &[]);
    let state = of(call.mem, r);
    call.mem.edit(state).flags = flag::BARE;
    Some(r)
}

/// The constructor of every interface of an event.
pub fn construct(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let home = web(call.interpreter.store).home(call.data());
    let kind = Value::name(name(call, 0).0);
    let r = make(call.interpreter, call.mem, home, kind, call.given(1));
    platform::made(call, r)
}

fn name(call: &Call<'_, '_>, i: usize) -> Name {
    use crate::given::GivenText;
    call.name_of(i)
}

/// DOM §2.2 "initialize", where the event is not dispatched. The standard forgets the target too; Chrome 159 keeps it.
fn initialize(call: &mut Call<'_, '_>) -> bool {
    let (this, kind) = (this(call), Value::name(name(call, 0).0));
    let given = [(1, flag::BUBBLES), (2, flag::CANCELABLE)];
    let flags = given.map(|(i, flag)| {
        if call.given(i) == Value::TRUE {
            flag
        } else {
            0
        }
    });
    let event = call.mem.edit(this);
    if event.flags & flag::DISPATCHED != 0 {
        return false;
    }
    event.flags = event.flags & flag::COMPOSED | flags[0] | flags[1];
    event.kind = kind;
    true
}

/// DOM §2.2 composedPath(): the targets but for those in a closed shadow tree that the current one lies outside of.
fn composed_path(mem: &Mem, event: Ref<Occurrence>) -> Vec<Value> {
    let (path, current) = (*mem.get(event).path, mem.get(event).current);
    let get = |i: u32, value: u32| path.get(mem, i * ITEM + value).expect("inside the path");
    let count = path.len() / ITEM;
    let Some(at) = (0..count).find(|i| get(*i, 0) == current) else {
        return Vec::new();
    };
    let has = |i: u32, bit: i32| get(i, 3).as_int().expect("the bits of an item") & bit != 0;
    // How deep the current target lies in closed trees, beginning at the last item, which lies in none.
    let depth = |i: u32| i32::from(has(i, closed::ROOT));
    let mut hidden = 0;
    for i in (at..count).rev() {
        hidden += depth(i);
        if i != at {
            hidden -= i32::from(has(i, closed::SLOT));
        }
    }
    // On both sides of it the level says what it cannot see: one that lies deeper than the least met so far.
    let side = |all: &mut dyn Iterator<Item = u32>, enters: i32, leaves: i32| {
        let (mut level, mut most, mut seen) = (hidden, hidden, Vec::new());
        for i in all {
            if has(i, enters) {
                level += 1;
            }
            if level <= most {
                seen.push(get(i, 0));
            }
            if has(i, leaves) {
                level -= 1;
                most = most.min(level);
            }
        }
        seen
    };
    let mut before = side(&mut (0..at).rev(), closed::ROOT, closed::SLOT);
    before.reverse();
    before.push(current);
    before.extend(side(&mut (at + 1..count), closed::SLOT, closed::ROOT));
    before
}

/// The place of `relatedTarget` in the dictionary that an event was made of, and the node there, if it has one.
pub fn related(mem: &Mem, r: Ref<Object>) -> Option<(Ref<Row>, u32, Ref<Object>)> {
    let home = platform::home(mem, r)?;
    let (place, row) = (field(home, "relatedTarget")?, mem.get(of(mem, r)).fields);
    let target = mem.get(row).cells.get(mem, place)?.as_object()?;
    Some((row, place, target))
}

pub const MEMBERS: &[Built] = &[
    does(NEW, construct),
    does("type", |call| Ok(call.mem.get(this(call)).kind)),
    does("target", target),
    does("srcElement", target),
    does("currentTarget", |call| Ok(call.mem.get(this(call)).current)),
    does("composedPath", |call| {
        let targets = composed_path(call.mem, this(call));
        let targets = List::default().extend(call.mem, targets);
        Ok(call.interpreter.array(call.mem, targets))
    }),
    does("eventPhase", |call| {
        Ok(Value::int(call.mem.get(this(call)).phase as i32))
    }),
    does("stopPropagation", |call| raise(call, flag::STOPPED)),
    attribute(
        "cancelBubble",
        |call| has(call, flag::STOPPED),
        |call| {
            let is_set = call.given(0) == Value::TRUE;
            raise(call, if is_set { flag::STOPPED } else { 0 })
        },
    ),
    does("stopImmediatePropagation", |call| {
        raise(call, flag::STOPPED | flag::STOPPED_NOW)
    }),
    does("bubbles", |call| has(call, flag::BUBBLES)),
    does("cancelable", |call| has(call, flag::CANCELABLE)),
    attribute(
        "returnValue",
        |call| {
            let is_canceled = call.mem.get(this(call)).flags & flag::CANCELED != 0;
            Ok(Value::boolean(!is_canceled))
        },
        |call| match call.given(0) {
            Value::FALSE => prevent(call),
            _ => Ok(Value::UNDEFINED),
        },
    ),
    does("preventDefault", prevent),
    does("defaultPrevented", |call| has(call, flag::CANCELED)),
    does("composed", |call| has(call, flag::COMPOSED)),
    does("isTrusted", |call| has(call, flag::TRUSTED)),
    does("timeStamp", |call| {
        Ok(Value::number(call.mem.get(this(call)).time))
    }),
    does("initEvent", |call| {
        initialize(call);
        Ok(Value::UNDEFINED)
    }),
];

/// The constructor alone, for an interface whose other members are its own.
pub const NEW_ONE: &[Built] = &[does(NEW, construct)];

pub const CUSTOM: &[Built] = &[does("initCustomEvent", |call| {
    fill(call, Home::CustomEvent, &["detail"])
})];

pub const UI: &[Built] = &[
    does("initUIEvent", |call| {
        fill(call, Home::UIEvent, &["view", "detail"])
    }),
    does("which", crate::keyboard::which),
];

pub const TEXT: &[Built] = &[does("initTextEvent", |call| {
    fill(call, Home::TextEvent, &["view", "data"])
})];

pub const STORAGE: &[Built] = &[does("initStorageEvent", |call| {
    let names = ["key", "oldValue", "newValue", "url", "storageArea"];
    fill(call, Home::StorageEvent, &names)
})];

pub const MESSAGE: &[Built] = &[does("initMessageEvent", |call| {
    let names = ["data", "origin", "lastEventId", "source", "ports"];
    fill(call, Home::MessageEvent, &names)
})];
