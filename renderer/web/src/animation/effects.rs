//! Web Animations §6.5 The AnimationEffect interface and §6.6 The KeyframeEffect interface, with §6.8 The Animatable interface mixin.

use super::argument::easing_of;
use super::keyframes::{EACH, attribute_of, frame, short};
use super::members::part;
use super::playback::{effect_changed, set_target};
use super::{cell, effect, item, items, of, row, set, timing, word};
use crate::computed::{self, Subject};
use crate::given::Given;
use crate::member::{Built, NEW, attribute, does, steps, web};
use crate::select::Answers;
use crate::{boxes, exception, platform, style, window};
use renderer_base::Text;
use renderer_css::block::Of;
use renderer_css::properties::{LONGHANDS, Property};
use renderer_css::value_text;
use renderer_dom::node::Node;
use renderer_dom::{Space, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::object::{Class, ObjectValue};
use renderer_js::property::Key;
use renderer_js::store::{Name, PLAIN, Store};
use renderer_js::{need, text};
use std::collections::BTreeMap;

/// The places of the members of a converted `KeyframeAnimationOptions`, whose first are those of `EffectTiming`.
mod option {
    pub const DELAY: u32 = 0;
    pub const DIRECTION: u32 = 1;
    pub const DURATION: u32 = 2;
    pub const EASING: u32 = 3;
    pub const END_DELAY: u32 = 4;
    pub const FILL: u32 = 5;
    pub const ITERATION_START: u32 = 6;
    pub const ITERATIONS: u32 = 7;
    pub const COMPOSITE: u32 = 9;
    pub const PSEUDO: u32 = 11;
    pub const ID: u32 = 12;
    pub const TIMELINE: u32 = 15;
}

const TIMINGS: [(u32, u32); 8] = [
    (option::DELAY, effect::DELAY),
    (option::DIRECTION, effect::DIRECTION),
    (option::DURATION, effect::DURATION),
    (option::EASING, effect::EASING),
    (option::END_DELAY, effect::END_DELAY),
    (option::FILL, effect::FILL),
    (option::ITERATION_START, effect::ITERATION_START),
    (option::ITERATIONS, effect::ITERATIONS),
];

/// §6.5.4 "Update the timing properties of an effect" from a dictionary: what is given of them, or why it cannot be.
fn timed(
    store: &Store,
    mem: &mut Mem,
    given: &[Value],
    to: &mut [Value; effect::COUNT],
) -> Result<(), String> {
    for (from, place) in TIMINGS {
        let v = given.get(from as usize).copied().unwrap_or(Value::HOLE);
        if v == Value::HOLE {
            continue;
        }
        let number = v.as_number();
        let v = match from {
            option::ITERATION_START if number.is_some_and(|of| of < 0.0) => {
                return Err("iterationStart must be non-negative".to_owned());
            }
            option::ITERATIONS if number.is_none_or(|of| of.is_nan() || of < 0.0) => {
                return Err("iterationCount must be non-negative".to_owned());
            }
            option::DURATION => {
                let is_time = match number {
                    Some(of) => of >= 0.0,
                    None => text::whole(store, mem, v).is("auto"),
                };
                if !is_time {
                    return Err("duration must be non-negative or auto".to_owned());
                }
                v
            }
            option::EASING => easing_of(store, mem, v)?,
            _ => v,
        };
        to[place as usize] = v;
    }
    Ok(())
}

/// The cells of an effect whose timing is what a dictionary has where it is not given.
pub fn defaults(store: &Store) -> [Value; effect::COUNT] {
    let name = |of: &str| Value::name(store.name(of).0);
    let mut cells = [Value::NULL; effect::COUNT];
    for (at, v) in [
        (effect::COMPOSITE, name("replace")),
        (effect::DELAY, Value::int(0)),
        (effect::DIRECTION, name("normal")),
        (effect::DURATION, name("auto")),
        (effect::EASING, name("linear")),
        (effect::END_DELAY, Value::int(0)),
        (effect::FILL, name("auto")),
        (effect::ITERATION_START, Value::int(0)),
        (effect::ITERATIONS, Value::int(1)),
    ] {
        cells[at as usize] = v;
    }
    cells
}

/// The options that a script gave: a duration alone, or a dictionary.
fn options(mem: &Mem, v: Value) -> Vec<Value> {
    match v.as_number() {
        Some(_) => vec![Value::HOLE, Value::HOLE, v],
        None => items(mem, v),
    }
}

/// A new effect of an element, or none, with the keyframes.
fn new(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (target, keyframes): (Value, Value),
    options: &[Value],
) -> Result<Value, String> {
    let mut cells = defaults(interpreter.store);
    timed(interpreter.store, mem, options, &mut cells)?;
    cells[effect::TARGET as usize] = target;
    cells[effect::KEYFRAMES as usize] = keyframes;
    for (from, to) in [
        (option::COMPOSITE, effect::COMPOSITE),
        (option::PSEUDO, effect::PSEUDO),
    ] {
        let given = options.get(from as usize).copied();
        if let Some(v) = given.filter(|v| *v != Value::HOLE) {
            cells[to as usize] = v;
        }
    }
    Ok(made(interpreter, mem, cells))
}

pub fn made(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    cells: [Value; effect::COUNT],
) -> Value {
    let state = row(mem, cells);
    Value::object(platform::make(
        interpreter,
        mem,
        Home::KeyframeEffect,
        state,
    ))
}

pub(super) const GOT: usize = OWN;

/// Has the keyframes of an argument read for the function that runs.
fn reads(s: &mut Step<'_, '_>, given: Value, then: i32) -> Next {
    let machine = web(s.interpreter.store).keyframes;
    let store = s.interpreter.store;
    let context = web(store).context_of(store, s.mem, s.object(A));
    s.run(
        machine,
        [given, Value::HOLE, Value::int(context)],
        GOT,
        then,
    )
}

fn throws(s: &mut Step<'_, '_>, why: &str) -> Next {
    let web = web(s.interpreter.store);
    let callee = s.object(A);
    let context = web.context_of(s.interpreter.store, s.mem, callee);
    let why = web.refusal(context, why);
    s.type_error(&why)
}

/// §6.8 The Animatable interface mixin, `animate()`.
fn animate(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        let given = s.given(0);
        return reads(s, given, 1);
    }
    let options = options(s.mem, s.given(1));
    let given = |at: u32| {
        let v = options.get(at as usize).copied();
        v.filter(|v| *v != Value::HOLE)
    };
    if given(option::PSEUDO).is_some_and(|of| of != Value::NULL) {
        return Next::Gap("an animation of a pseudo-element");
    }
    let what = (s.at(B), s.at(GOT));
    let effect = match new(s.interpreter, s.mem, what, &options) {
        Ok(effect) => effect,
        Err(why) => return throws(s, &why),
    };
    let timeline = given(option::TIMELINE);
    let timeline = timeline.unwrap_or_else(|| super::timeline(s.interpreter, s.mem));
    let with = given(option::ID).map(|id| (super::of::ID, id));
    let what = (effect, timeline);
    let home = Home::Animation;
    let made = super::playback::make(s.interpreter, s.mem, home, what, with.as_slice());
    match super::playback::play(s.interpreter, s.mem, made, true) {
        Ok(()) => Next::Return(made),
        Err(why) => throws(s, why),
    }
}

fn construct(s: &mut Step<'_, '_>) -> Next {
    // The second overload is a copy of another effect.
    let first = s.given(0).as_object();
    let is_copy = first
        .is_some_and(|r| platform::implements(s.interpreter.store, s.mem, r, Home::KeyframeEffect));
    if is_copy {
        let state = platform::state(s.mem, first.expect("an effect"));
        let mut cells = items(s.mem, state);
        cells[effect::ANIMATION as usize] = Value::NULL;
        cells[effect::RULED as usize] = Value::NULL;
        let cells = cells.try_into().expect("as many");
        let made = made(s.interpreter, s.mem, cells);
        return Next::Return(made);
    }
    if s.stage() == 0 {
        let given = s.given(1);
        return reads(s, given, 1);
    }
    let options = options(s.mem, s.given(2));
    let what = (s.given(0), s.at(GOT));
    match new(s.interpreter, s.mem, what, &options) {
        Ok(effect) => Next::Return(effect),
        Err(why) => throws(s, &why),
    }
}

/// An object with these members.
pub(super) fn object(call: &mut Call<'_, '_>, members: &[(Value, Value)]) -> Value {
    let above = call
        .interpreter
        .intrinsic(call.mem, renderer_js::realm::Intrinsic::ObjectPrototype);
    let made = call
        .interpreter
        .object_of(call.mem, Class::Ordinary, above, &[]);
    for (name, v) in members {
        let key = Key::Name(Name(name.as_name().expect("a name")));
        call.interpreter.define_own(call.mem, made, key, *v, PLAIN);
    }
    Value::object(made)
}

pub(super) fn name(call: &Call<'_, '_>, of: &str) -> Value {
    Value::name(call.interpreter.store.name(of).0)
}

/// §6.5 `getTiming()`, and with `computes` `getComputedTiming()`.
fn get_timing(call: &mut Call<'_, '_>, computes: bool) -> Result<Value, Stop> {
    let this = call.this;
    // Of one that a style made it is that of the style as it is by now.
    if ruled(call.mem, this).is_some() {
        super::css::settled(call.interpreter, call.mem);
    }
    let own = |call: &Call<'_, '_>, at: u32| cell(call.mem, this, at);
    let mut members = Vec::new();
    for (of, at) in [
        ("delay", effect::DELAY),
        ("direction", effect::DIRECTION),
        ("duration", effect::DURATION),
        ("easing", effect::EASING),
        ("endDelay", effect::END_DELAY),
        ("fill", effect::FILL),
        ("iterationStart", effect::ITERATION_START),
        ("iterations", effect::ITERATIONS),
    ] {
        let v = own(call, at);
        let v = match of {
            "easing" => short(call.interpreter.store, call.mem, v),
            "duration" if computes && v.as_number().is_none() => Value::int(0),
            "fill" if computes && text::whole(call.interpreter.store, call.mem, v).is("auto") => {
                name(call, "none")
            }
            _ => v,
        };
        members.push((name(call, of), v));
    }
    if computes {
        let timing = timing(call.interpreter.store, call.mem, this);
        let animation = own(call, effect::ANIMATION);
        let (mut time, mut at) = (None, timing.at(None, false));
        if animation != Value::NULL {
            time = super::time(call.interpreter, call.mem, animation);
            at = super::at(call.interpreter, call.mem, animation, &timing);
        }
        let progress = super::progress(call.interpreter, call.mem, this, &at);
        let number = |of: Option<f64>| of.map_or(Value::NULL, Value::number);
        for (of, v) in [
            ("activeDuration", Value::number(timing.active())),
            ("currentIteration", number(at.iteration)),
            ("endTime", Value::number(timing.end())),
            ("localTime", number(time)),
            ("progress", number(progress)),
        ] {
            members.push((name(call, of), v));
        }
    }
    Ok(object(call, &members))
}

fn get_keyframes(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let mut all = List::default();
    let this = call.this;
    let keyframes = match says_computed(call.mem, this) {
        Some(target) => computed(call.interpreter, call.mem, this, target),
        None => items(call.mem, cell(call.mem, this, effect::KEYFRAMES)),
    };
    for keyframe in keyframes {
        let own = |call: &Call<'_, '_>, at: u32| item(call.mem, keyframe, at);
        let easing = own(call, frame::EASING);
        let easing = short(call.interpreter.store, call.mem, easing);
        let mut members = vec![
            (name(call, "offset"), own(call, frame::OFFSET)),
            (name(call, "easing"), easing),
            (name(call, "composite"), own(call, frame::COMPOSITE)),
        ];
        let values = items(call.mem, own(call, frame::VALUES));
        let own_values = values.chunks(EACH).filter(|value| value[2] != Value::HOLE);
        let before = members.len();
        members.extend(own_values.map(|value| (value[0], value[2])));
        // One that a rule has for what is beneath alone is none of an effect that no style has any longer.
        if members.len() == before && !values.is_empty() {
            continue;
        }
        members.push((name(call, "computedOffset"), own(call, frame::COMPUTED)));
        let made = object(call, &members);
        all = all.push(call.mem, made);
    }
    Ok(call.interpreter.array(call.mem, all))
}

/// The element whose style an effect has its keyframes from by a rule, if it does.
fn says_computed(mem: &Mem, of: Value) -> Option<Ref<Node>> {
    let is_ruled = ruled(mem, of).is_some_and(|given| given & KEYFRAMES == 0);
    // Such an effect is of an animation.
    let animation = is_ruled.then(|| cell(mem, of, effect::ANIMATION))?;
    // Those of a transition are written as computed ones.
    let is_transition = cell(mem, animation, of::IS_TRANSITION) == Value::TRUE;
    super::target(mem, animation).filter(|_| !is_transition)
}

/// The bit of the keyframes behind those of `TIMINGS`.
pub(super) const KEYFRAMES: i32 = 1 << TIMINGS.len();

/// What a script has given an effect that a style made, a bit for each, or none for an effect of a script.
fn ruled(mem: &Mem, of: Value) -> Option<i32> {
    cell(mem, of, effect::RULED).as_int()
}

/// Notes that a script gives an effect these.
fn give(mem: &mut Mem, of: Value, bits: i32) {
    if let Some(given) = ruled(mem, of) {
        set(mem, of, effect::RULED, Value::int(given | bits));
    }
}

/// Whether a cell of an effect still follows the style of its element.
pub fn follows(mem: &Mem, of: Value, place: u32) -> bool {
    let bit = TIMINGS.iter().position(|(_, own)| *own == place);
    let bit = bit.map_or(KEYFRAMES, |at| 1 << at);
    ruled(mem, of).is_some_and(|given| given & bit == 0)
}

/// css-animations-2 §3.2 Processing Keyframes: those of a rule with the computed values of all, without the custom ones as in Chrome 159.
pub(super) fn computed(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Value,
    target: Ref<Node>,
) -> Vec<Value> {
    let store = interpreter.store;
    let styled = super::css::settled_for(interpreter, mem, target);
    let mut made = Vec::new();
    for keyframe in items(mem, cell(mem, of, effect::KEYFRAMES)) {
        let mut own: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
        for value in items(mem, item(mem, keyframe, frame::VALUES)).chunks(EACH) {
            let name = word(store, mem, value[1]);
            let text = match value[2] {
                Value::HOLE => Text::from(""),
                value => {
                    let value = text::whole(store, mem, value);
                    Text::from(format!("{name}: {value}").as_str())
                }
            };
            let style = styled.over(&Answers::new(store, mem), target, text);
            let longhands = Property::of(&name).map_or(Vec::new(), |of| of.longhands());
            for at in longhands {
                if let Some(style) = &style {
                    let value = style.get(at);
                    let text = value_text::write_exactly(store, value.values(), value.items());
                    own.insert(at, text);
                }
            }
        }
        let mut values = Vec::new();
        for (at, text) in own {
            let name = LONGHANDS[usize::from(at)].name;
            let text = text::of_units(mem, &text);
            let css = Value::name(store.name(name).0);
            values.extend([Value::name(store.name(&attribute_of(name)).0), css, text]);
        }
        let values = row(mem, values);
        let cells = [0, 1, 2, 3].map(|at| item(mem, keyframe, at));
        made.push(row(mem, cells.into_iter().chain([values])));
    }
    made
}

pub const TIMED: &[Built] = &[
    does("getTiming", |call| get_timing(call, false)),
    does("getComputedTiming", |call| get_timing(call, true)),
    does("updateTiming", |call| {
        let (this, given) = (call.this, items(call.mem, call.given(0)));
        let state = platform::state(call.mem, this.as_object().expect("an effect"));
        let mut cells: [Value; effect::COUNT] = items(call.mem, state).try_into().expect("as many");
        if let Err(why) = timed(call.interpreter.store, call.mem, &given, &mut cells) {
            let web = web(call.interpreter.store);
            let context = web.context_of(call.interpreter.store, call.mem, call.callee);
            let why = web.refusal(context, &why);
            return Err(call.type_error(&why));
        }
        for (at, v) in cells.into_iter().enumerate() {
            set(call.mem, this, at as u32, v);
        }
        let bits = TIMINGS.iter().enumerate().filter(|(_, (from, _))| {
            let v = given.get(*from as usize);
            v.is_some_and(|v| *v != Value::HOLE)
        });
        let bits = bits.map(|(at, _)| 1 << at).sum();
        give(call.mem, this, bits);
        effect_changed(call.interpreter, call.mem, this);
        Ok(Value::UNDEFINED)
    }),
];

pub const EFFECT: &[Built] = &[
    steps(NEW, 1, construct),
    attribute("target", part::<{ effect::TARGET }>, |call| {
        let (this, to) = (call.this, call.given(0));
        set_target(call.interpreter, call.mem, this, to);
        Ok(Value::UNDEFINED)
    }),
    attribute(
        "pseudoElement",
        part::<{ effect::PSEUDO }>,
        |call| match call.given(0) {
            Value::NULL => Ok(Value::UNDEFINED),
            _ => Err(Stop::Gap("an animation of a pseudo-element")),
        },
    ),
    attribute("composite", part::<{ effect::COMPOSITE }>, |call| {
        let (this, to) = (call.this, call.given(0));
        set(call.mem, this, effect::COMPOSITE, to);
        effect_changed(call.interpreter, call.mem, this);
        Ok(Value::UNDEFINED)
    }),
    does("getKeyframes", get_keyframes),
    steps("setKeyframes", 1, |s| {
        if s.stage() == 0 {
            let given = s.given(0);
            return reads(s, given, 1);
        }
        let (this, to) = (s.at(B), s.at(GOT));
        set(s.mem, this, effect::KEYFRAMES, to);
        give(s.mem, this, KEYFRAMES);
        effect_changed(s.interpreter, s.mem, this);
        Next::Return(Value::UNDEFINED)
    }),
];

/// The place of `subtree` in a converted GetAnimationsOptions.
const SUBTREE: u32 = 1;

pub const ANIMATABLE: &[Built] = &[
    steps("animate", 1, animate),
    steps("getAnimations", 0, |s| {
        need!(boxes::styles_ready(s));
        let (this, goes_in) = (s.this_node(), s.given_field(0, SUBTREE) == Value::TRUE);
        Next::Return(listed_of(s, this, goes_in))
    }),
];

fn listed_of(s: &mut Step<'_, '_>, this: Ref<Node>, goes_in: bool) -> Value {
    super::members::listed(s, |mem, target| match goes_in {
        true => super::members::is_in(mem, target, this),
        false => target == this,
    })
}

/// §6.4 `commitStyles()`: what the animation makes of its element's style goes into the `style` attribute.
pub(super) fn commit(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let animation = call.this;
    let Some(target) = super::target(call.mem, animation) else {
        let why = "Animation does not have a target element.";
        return Err(exception::throw(call, "NoModificationAllowedError", why));
    };
    let document = window::document(call.interpreter, call.mem);
    let space = call.mem.get(target).name().space();
    if !matches!(space, Space::Html | Space::Svg | Space::MathMl) {
        let why = "Animation's target has no style attribute.";
        return Err(exception::throw(call, "NoModificationAllowedError", why));
    }
    super::css::settled(call.interpreter, call.mem);
    if !crate::tree::is_connected(call.mem, target) || document.is_none() {
        let why = "Target element is not rendered.";
        return Err(exception::throw(call, "InvalidStateError", why));
    }
    let effect = cell(call.mem, animation, super::of::EFFECT);
    let mut names: Vec<String> = Vec::new();
    for keyframe in items(call.mem, cell(call.mem, effect, effect::KEYFRAMES)) {
        for value in items(call.mem, item(call.mem, keyframe, frame::VALUES)).chunks(EACH) {
            let name = word(call.interpreter.store, call.mem, value[1]);
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    super::tick(call.interpreter, call.mem);
    commit_all(call.interpreter, call.mem, target, &names)?;
    Ok(Value::UNDEFINED)
}

fn commit_all(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    target: Ref<Node>,
    names: &[String],
) -> Result<(), Stop> {
    let store = interpreter.store;
    let styled = super::css::settled_for(interpreter, mem, target);
    let style = styled.whole_style(&Answers::new(store, mem), target, None);
    for name in names {
        let units: Vec<u16> = name.encode_utf16().collect();
        let Some(of) = Of::named(store, &units) else {
            continue;
        };
        let longhand = Property::of(name).and_then(|of| of.longhand().map(|_| of.0));
        let value = match longhand {
            Some(at) => {
                let value = style.get(at);
                let text = value_text::write_exactly(store, value.values(), value.items());
                text::of_units(mem, &text)
            }
            None => computed::text(interpreter, mem, Subject::of(target), of),
        };
        style::put(interpreter, mem, target, of, value)?;
    }
    Ok(())
}
