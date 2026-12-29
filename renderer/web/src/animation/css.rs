//! css-transitions-1 §3 Starting of transitions and css-animations-1 §2: the animations that an element's style begins, changes and
//! ends, once at each style change event, and what their element is told of them.
//!
//! Such an event is wherever the styles are brought up for a frame or for who asks. What changed since the last one is what
//! `Resolver` has made again.
//!
//! Residual. Not covered: transitions by the names of logical longhands; `@starting-style`; and keyframes that a rule changes while they
//! run. The next diffs build: the longhand that a logical one is; the style before the first one; and the animations that a name's rule
//! is in. Absence shows as: a panel that opens at once where another browser has it slide.

use super::members::part;
use super::timeline;
use super::timing::{Fill, Phase, Timing};
use super::{
    PLAYS, State, all_of, cell, effect, effects, item, items, keyframes, of, playback, row, set,
    word,
};
use crate::boxes;
use crate::member::Built;
use crate::member::does;
use crate::select::Answers;
use crate::sheets::{self, Styled};
use crate::state::States;
use crate::{event, event::flag, rendering, target, window};
use renderer_base::{Text, Work};
use renderer_css::block::Of;
use renderer_css::keyframes::{Frame, with_ends};
use renderer_css::keywords::kw;
use renderer_css::motion::{self, Line, Named};
use renderer_css::properties::{LONGHANDS, Property, longhand};
use renderer_css::recalc::Moved;
use renderer_css::style::{Computed, Style};
use renderer_css::{interpolate, value_text};
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::shadow;
use renderer_dom::{Kind, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::{property, text};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub const ANIMATION: &[Built] = &[does("animationName", part::<{ of::NAME }>)];
pub const TRANSITION: &[Built] = &[does("transitionProperty", part::<{ of::NAME }>)];

/// The own names under which an element keeps rows of what its style began: css-animations-2 §2.1 "owning element".
const ANIMATIONS: Name = Name::CSS_ANIMATIONS;
const TRANSITIONS: Name = Name::CSS_TRANSITIONS;

/// The cells of a row of the first: the animation, which places the style had rest, a letter for each, and what the style and the rule of its name said of
/// it, as a text that is the same as long as these say the same.
mod began {
    pub const ANIMATION: u32 = 0;
    pub const RESTS: u32 = 1;
    pub const SAYS: u32 = 2;
}

/// Those of the second: css-transitions-1 §3 "running transitions", each with its "end value", its "reversing-adjusted start value" and
/// its "reversing shortening factor".
mod runs {
    pub const ANIMATION: u32 = 0;
    pub const PROPERTY: u32 = 1;
    pub const END: u32 = 2;
    pub const START: u32 = 3;
    pub const FACTOR: u32 = 4;
}

fn rows(store: &Store, mem: &Mem, r: Ref<Node>, key: Name) -> Vec<Value> {
    let kept = property::kept(store, mem, r, key);
    kept.map_or(Vec::new(), |row| items(mem, row))
}

fn keep(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    key: Name,
    all: Vec<Value>,
) {
    if !all.is_empty() || !rows(interpreter.store, mem, r, key).is_empty() {
        let all = List::default().extend(mem, all);
        super::keep(interpreter, mem, r, key, all);
    }
}

/// The styles of the document as they are now, with the animations and transitions that their changes begin.
pub fn settled(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Arc<Styled> {
    let document = window::document(interpreter, mem);
    let frames = rendering::of(interpreter, mem);
    loop {
        super::tick(interpreter, mem);
        let styled = sheets::styled(interpreter, mem);
        let count = Changes::count(mem, document);
        if mem.get(frames).settled == count && !styled.has_moved() {
            return styled;
        }
        let answers = Answers::new(interpreter.store, mem);
        while styled
            .follow(&answers, &mut Work::new(u32::MAX))
            .is_pending()
        {}
        let is_settled = answers.settled().is_ok();
        if !is_settled {
            // What was made is not what the path may answer, and is made again once it is asked.
            styled.boxes.take_examples();
        }
        let styled = match styled.has_moved() {
            true => sheets::alone(interpreter, mem, styled),
            false => styled,
        };
        let moved = styled.take_moved(mem);
        settle(interpreter, mem, &styled, moved);
        mem.edit(frames).settled = count;
        if Changes::count(mem, document) == count {
            return styled;
        }
    }
}

/// The same where the style of this element is to be known: that may go by the size of a container, for which all is laid out first.
pub fn settled_for(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
) -> Arc<Styled> {
    loop {
        super::tick(interpreter, mem);
        let mut styled = sheets::styled(interpreter, mem);
        if !styled.has_style(element) {
            styled = sheets::alone(interpreter, mem, styled);
        }
        let answers = Answers::new(interpreter.store, mem);
        let is_known = styled.boxes.is_done() || !styled.goes_by_size(&answers, element);
        if !is_known {
            styled = boxes::of_path(interpreter, mem, styled);
        }
        // It is one style change event, so nothing begins by the styles of before.
        let is_whole = is_known || boxes::whole(interpreter, mem, &styled);
        let was = Arc::downgrade(&styled);
        drop(styled);
        let now = settled(interpreter, mem);
        if is_known && was.ptr_eq(&Arc::downgrade(&now)) || !is_whole {
            return now;
        }
    }
}

/// The own name under which a document keeps a row of what left it since the last style change event, once something may move there.
const LEFT: Name = Name::LEFT_ANIMATIONS;

/// A node leaves its place. What is in it has no style any longer, be it that it comes back at once.
pub fn left(store: &Store, mem: &mut Mem, r: Ref<Node>) {
    let document = mem.get(r).owner();
    if let Some(row) = property::kept(store, mem, document, LEFT) {
        Row::push(mem, Row::at(row), Value::object(r));
    }
}

fn settle(interpreter: &mut Interpreter<'_>, mem: &mut Mem, styled: &Styled, moved: Vec<Moved>) {
    let document = window::document(interpreter, mem);
    if !super::may_begin(interpreter, mem) {
        return;
    }
    let left = rows(interpreter.store, mem, document, LEFT);
    let left: Vec<Ref<Node>> = left
        .into_iter()
        .filter_map(ObjectValue::as_object)
        .collect();
    super::keep(interpreter, mem, document, LEFT, List::default());
    let has_left = |mem: &Mem, r| left.iter().any(|root| stands_in(mem, r, *root));
    let moved = came_back(mem, styled, &left, moved);
    let staying = moved.iter().filter(|moved| stays(interpreter.store, moved));
    let staying: Vec<Ref<Node>> = staying.map(|moved| moved.element).collect();
    // Those that move by themselves are asked whether they are still shown, be it that something around them is not.
    for animation in all_of(interpreter.store, mem, document) {
        let owner = cell(mem, animation, of::OWNER).as_object();
        if let Some(owner) = owner
            && (!styled.is_shown(
                States {
                    store: interpreter.store,
                    mem,
                },
                owner,
                &staying,
            ) || has_left(mem, owner))
        {
            for key in [ANIMATIONS, TRANSITIONS] {
                keep(interpreter, mem, owner, key, Vec::new());
            }
            playback::cancel(interpreter, mem, animation);
        }
    }
    let mut begun: HashSet<Ref<Node>> = HashSet::new();
    for moved in ordered(
        States {
            store: interpreter.store,
            mem,
        },
        styled,
        document,
        moved,
    ) {
        let parent = |r: &Ref<Node>| shadow::around(interpreter.store, mem, *r);
        let mut around = std::iter::successors(parent(&moved.element), parent);
        if around.any(|r| begun.contains(&r)) {
            // What is around it moves from now on, and with it what it has from there.
            styled.put_back(moved);
            continue;
        }
        if !styled.is_shown(
            States {
                store: interpreter.store,
                mem,
            },
            moved.element,
            &staying,
        ) {
            continue;
        }
        let animates = animations(interpreter, mem, styled, &moved);
        if transitions(interpreter, mem, styled, &moved) || animates {
            begun.insert(moved.element);
        }
    }
}

/// css-display-4 §2.9: whether an element that is `display: none` from now on is shown until the transition of that ends.
fn stays(store: &Store, moved: &Moved) -> bool {
    let display = Of::Property(Property(longhand("display")));
    let is_hidden = motion::is_none(&moved.after)
        && moved
            .before
            .as_ref()
            .is_some_and(|before| !motion::is_none(before));
    is_hidden
        && motion::transition(store, &moved.after, display)
            .is_some_and(|(timing, allows)| allows && timing.combined() > 0.0)
}

/// Whether an element is in one that left, be it through shadow trees.
fn stands_in(mem: &Mem, r: Ref<Node>, around: Ref<Node>) -> bool {
    around_it(mem, r).any(|r| r == around)
}

fn around_it(mem: &Mem, r: Ref<Node>) -> impl Iterator<Item = Ref<Node>> {
    let above = |r: &Ref<Node>| {
        let node = mem.get(*r);
        match node.parent().some() {
            None if node.is_a(Kind::Fragment) => node.host().some(),
            parent => parent,
        }
    };
    std::iter::successors(Some(r), above)
}

/// Of what left and came back it is as if there had been no style.
fn came_back(mem: &Mem, styled: &Styled, left: &[Ref<Node>], mut moved: Vec<Moved>) -> Vec<Moved> {
    for root in left {
        for moved in &mut moved {
            if stands_in(mem, moved.element, *root) {
                moved.before = None;
            }
        }
        let others = styled.animated_in(mem, *root);
        let is_new = |other: &Moved| moved.iter().all(|moved| moved.element != other.element);
        let others: Vec<Moved> = others.into_iter().filter(is_new).collect();
        moved.extend(others);
    }
    moved
}

/// Those that changed, and what is in one that is shown from now on, in the order of the tree.
fn ordered(
    States { store, mem }: States<'_>,
    styled: &Styled,
    document: Ref<Node>,
    mut moved: Vec<Moved>,
) -> Vec<Moved> {
    let mut has: HashSet<Ref<Node>> = moved.iter().map(|moved| moved.element).collect();
    let (mut others, mut shown) = (Vec::new(), HashSet::new());
    for one in &mut moved {
        let is_none = |before: &Arc<Style>| motion::is_none(before);
        if let Some(before) = one.before.take_if(|before| is_none(before))
            && !is_none(&one.after)
            && motion::hides(store, mem, one.element, &before)
        {
            shown.insert(one.element);
            others.extend(styled.animated_in(mem, one.element));
        }
    }
    for one in moved.iter_mut().filter(|_| !shown.is_empty()) {
        // css-transitions-1 §3: in one that was not rendered there was no style to begin from.
        if around_it(mem, one.element).any(|r| shown.contains(&r)) {
            one.before = None;
        }
    }
    others.retain(|other: &Moved| has.insert(other.element));
    moved.extend(others);
    if moved.len() > 1 {
        let mut places: HashMap<Ref<Node>, usize> = HashMap::new();
        let mut at = Some(document);
        let mut place = 0;
        while let Some(r) = at.filter(|_| places.len() < moved.len()) {
            if has.contains(&r) {
                places.insert(r, place);
            }
            place += 1;
            at = node::after(mem, document, r).map(|(next, _)| next);
        }
        // What stands in a shadow tree comes behind.
        moved.sort_by_key(|moved| places.get(&moved.element).copied().unwrap_or(usize::MAX));
    }
    moved
}

/// css-animations-1 §4.2: the animations that the style names, matched with those that there are from the last on. Whether one began or
/// ended, or is another.
fn animations(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    styled: &Styled,
    moved: &Moved,
) -> bool {
    let (store, element) = (interpreter.store, moved.element);
    let mut old = rows(store, mem, element, ANIMATIONS);
    if old.is_empty() && !motion::animates(&moved.after) {
        return false;
    }
    let named = motion::animations(store, &moved.after);
    let mut matched = vec![None; named.len()];
    for (at, named) in named.iter().enumerate().rev() {
        let is_it = |row: &Value| {
            let animation = item(mem, *row, began::ANIMATION);
            text::units(store, mem, cell(mem, animation, of::NAME)) == named.name
        };
        matched[at] = old.iter().rposition(is_it).map(|at| old.remove(at));
    }
    let mut changed = !old.is_empty();
    for gone in old {
        let animation = item(mem, gone, began::ANIMATION);
        playback::cancel(interpreter, mem, animation);
    }
    let mut now = Vec::new();
    let rests = motion::rests(&moved.after);
    let marks: String = rests
        .iter()
        .map(|rests| if *rests { 'p' } else { 'r' })
        .collect();
    for (place, (named, own)) in named.iter().zip(matched).enumerate() {
        let name = store.intern(Text::from_units(&named.name));
        let mut frames = styled.keyframes(States { store, mem }, element, name);
        if let Some(frames) = &mut frames {
            with_ends(frames, &named.timing.easing);
        }
        let says = format!("{named:?}{frames:?}");
        let Some(row) = own else {
            if let Some(frames) = frames {
                let animation = begin(interpreter, mem, element, (named, place), &frames);
                let cells = [animation, written(mem, &marks), written(mem, &says)];
                now.push(super::row(mem, cells));
                changed = true;
            }
            continue;
        };
        let animation = item(mem, row, began::ANIMATION);
        let Some(frames) = frames else {
            playback::cancel(interpreter, mem, animation);
            changed = true;
            continue;
        };
        now.push(row);
        let place_of = Value::number(place as f64);
        if cell(mem, animation, of::ORDER) != place_of {
            set(mem, animation, of::ORDER, place_of);
            super::order_again(interpreter, mem, element);
            changed = true;
        }
        let effect = cell(mem, animation, of::EFFECT);
        if !text::whole(store, mem, item(mem, row, began::SAYS)).is(&says) && effect != Value::NULL
        {
            for (at, v) in effect_cells(store, mem, named, &frames) {
                if effects::follows(mem, effect, at) {
                    set(mem, effect, at, v);
                }
            }
            let says = written(mem, &says);
            super::set_item(mem, row, began::SAYS, says);
            timeline::changed(interpreter, mem, animation, &named.line);
            playback::effect_changed(interpreter, mem, effect);
            changed = true;
        }
        // As in Chrome 159 it is held against what the same place had, be it that another animation stood there.
        let before = word(store, mem, item(mem, row, began::RESTS));
        let had = before.as_bytes()[place % before.len()] == b'p';
        if before != marks {
            let marks = written(mem, &marks);
            super::set_item(mem, row, began::RESTS, marks);
        }
        let follows = cell(mem, animation, of::IS_PLAYED) != Value::TRUE
            && super::state(interpreter, mem, animation) != State::Idle;
        if had != named.is_paused && follows {
            // One without an end that goes backwards rests where it is, which no style can have it do.
            let _ = match named.is_paused {
                true => playback::pause(interpreter, mem, animation),
                false => playback::play(interpreter, mem, animation, false),
            };
        }
    }
    keep(interpreter, mem, element, ANIMATIONS, now);
    changed
}

/// The cells of the effect that the style gives an animation.
fn effect_cells(
    store: &Store,
    mem: &mut Mem,
    named: &Named,
    frames: &[Frame],
) -> Vec<(u32, Value)> {
    let name = |of: &str| Value::name(store.name(of).0);
    let keyframes = keyframes::of_rule(store, mem, frames, &named.timing.easing);
    let duration = match named.is_auto {
        true => name("auto"),
        false => Value::number(named.timing.duration),
    };
    vec![
        (effect::KEYFRAMES, keyframes),
        (effect::COMPOSITE, name(named.composite)),
        (effect::DURATION, duration),
        (effect::DELAY, Value::number(named.timing.delay)),
        (effect::ITERATIONS, Value::number(named.iterations)),
        (effect::DIRECTION, name(named.direction)),
        (effect::FILL, name(named.fill)),
    ]
}

fn written(mem: &mut Mem, text: &str) -> Value {
    text::of_units(mem, &text.encode_utf16().collect::<Vec<u16>>())
}

fn begin(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
    (named, place): (&Named, usize),
    frames: &[Frame],
) -> Value {
    let store = interpreter.store;
    let cells = effect_cells(store, mem, named, frames);
    let name = text::of_units(mem, &named.name);
    let animation = start(
        interpreter,
        mem,
        element,
        Home::CSSAnimation,
        (name, place as f64),
        (cells, &named.line),
    );
    if named.is_paused {
        playback::pause(interpreter, mem, animation).expect("its rate is 1");
    }
    animation
}

/// A new animation of an element's style that plays, which its element is told of.
fn start(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
    home: Home,
    (name, order): (Value, f64),
    (with, line): (Vec<(u32, Value)>, &Line),
) -> Value {
    let mut cells = effects::defaults(interpreter.store);
    cells[effect::TARGET as usize] = Value::object(element);
    cells[effect::RULED as usize] = Value::int(0);
    for (at, v) in with {
        cells[at as usize] = v;
    }
    let effect = effects::made(interpreter, mem, cells);
    let (timeline, is_linked) = timeline::first(interpreter, mem, line);
    let is_transition = Value::boolean(home == Home::CSSTransition);
    let own = [
        (of::NAME, name),
        (of::OWNER, Value::object(element)),
        (of::IS_TRANSITION, is_transition),
        (of::ORDER, Value::number(order)),
        (of::LINKED, Value::boolean(is_linked)),
    ];
    let animation = playback::make(interpreter, mem, home, (effect, timeline), &own);
    match is_linked {
        // Its times come with a frame.
        true => {
            set(mem, animation, of::PENDING, PLAYS);
            rendering::ask(interpreter, mem);
            playback::update(interpreter, mem, animation, false, false);
        }
        false => playback::play(interpreter, mem, animation, true).expect("its rate is 1"),
    }
    // Chrome 159 tells of the first phase at once, so one that ends before a frame is told of all the same.
    tell(interpreter, mem, animation);
    animation
}

/// css-transitions-1 §3: which properties begin or end to go from one value to another, whether any does.
fn transitions(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    styled: &Styled,
    moved: &Moved,
) -> bool {
    let store = interpreter.store;
    let old = rows(store, mem, moved.element, TRANSITIONS);
    let Some(before) = moved.before.as_deref() else {
        return false;
    };
    let after: &Style = &moved.after;
    if old.is_empty() && !motion::moves(after) {
        return false;
    }
    let exact = |value: &Computed| value_text::write_exactly(store, value.values(), value.items());
    let current = after.get(longhand("color"));
    let is_way = |of, from: &Computed, to: &Computed| match of {
        Of::Property(at) => interpolate::is_continuous(at.0, from, to, current),
        Of::Custom(name) => styled.is_continuous(store, name, [from, to], current),
    };
    let value = |style: &Style, of| match of {
        Of::Property(at) => style.get(at.0).clone(),
        Of::Custom(name) => styled.custom(style, name),
    };
    // Those that a transition may be of. The custom ones are behind the others, by their names.
    let mut customs = motion::customs(store, after);
    let known = old.iter().filter_map(|row| {
        let name = Name(item(mem, *row, runs::PROPERTY).as_name()?);
        store
            .text(name)
            .to_string()
            .starts_with("--")
            .then_some(name)
    });
    customs.extend(known);
    customs.sort_by_key(|name| store.text(*name).to_string());
    customs.dedup();
    let longhands = motion::in_order().iter().copied();
    let longhands = longhands.filter(|at| !old.is_empty() || after.has_other(before, *at));
    let longhands = longhands.filter(|at| motion::may_change(*at));
    let all = longhands.map(|at| Of::Property(Property(at)));
    let all = all.chain(customs.into_iter().map(Of::Custom));
    let (mut now, mut changed) = (old.clone(), false);
    let mut begin = Vec::new();
    let frames = rendering::of(interpreter, mem);
    let generation = mem.get(frames).begun + 1.0;
    // As in Chrome 159 what an animation is seen of begins no transition.
    let moved_by = super::effects(store, mem, moved.element).into_iter();
    let moved_by = moved_by.filter(|layer| !layer.is_transition);
    let moved_by: HashSet<Of> = moved_by.map(|layer| layer.of).collect();
    for of in all {
        let (name, longhand_of) = match of {
            Of::Property(at) => (store.name(LONGHANDS[usize::from(at.0)].name), Some(at.0)),
            Of::Custom(name) => (name, None),
        };
        let to = &value(after, of);
        let is_it = |row: &Value| item(mem, *row, runs::PROPERTY) == Value::name(name.0);
        let own = now.iter().position(is_it);
        let was = &value(before, of);
        if own.is_none() && (was == to || moved_by.contains(&of)) {
            continue;
        }
        // Chrome 159 has a border without a line keep its width, which is said to be 0 where it is asked for.
        let line =
            longhand_of.and_then(|at| LONGHANDS[usize::from(at)].name.strip_suffix("-width"));
        let line = line.filter(|name| name.starts_with("border-") && !name.ends_with("image"));
        if let Some(line) = line.map(|name| longhand(&format!("{name}-style")))
            && [before, after].iter().any(|of| of.get(line).is(kw::NONE))
        {
            continue;
        }
        let said = motion::transition(store, after, of);
        let row = own.map(|own| now[own]).filter(|row| {
            let animation = item(mem, *row, runs::ANIMATION);
            super::state(interpreter, mem, animation) != State::Finished
        });
        let from = if row.is_some() {
            &value(&moved.shown, of)
        } else {
            was
        };
        let end = exact(to);
        let is_same =
            row.is_some_and(|row| text::units(store, mem, item(mem, row, runs::END)) == end);
        if is_same && said.is_some() {
            continue;
        }
        if let Some(own) = own {
            now.remove(own);
        }
        let goes = said.filter(|(timing, allows)| {
            from != to && timing.combined() > 0.0 && (*allows || is_way(of, from, to))
        });
        let mut way = goes.map(|(timing, _)| Way {
            start: exact(from),
            from: exact(from),
            to: end,
            timing,
            factor: 1.0,
        });
        if let Some(row) = row {
            if let Some(way) = &mut way {
                reverses(interpreter, mem, row, way);
            }
            playback::cancel(interpreter, mem, item(mem, row, runs::ANIMATION));
            changed = true;
        }
        if let Some(way) = way {
            begin.push((name, way));
        }
    }
    // Those that end are told of before those that begin.
    changed |= !begin.is_empty();
    for (name, way) in begin {
        let of = (name, generation);
        now.push(go(interpreter, mem, moved.element, of, &way));
    }
    if changed || now.len() != old.len() {
        keep(interpreter, mem, moved.element, TRANSITIONS, now);
    }
    changed
}

/// What a transition goes between, how, and its "reversing-adjusted start value" and "reversing shortening factor".
struct Way {
    from: Vec<u16>,
    to: Vec<u16>,
    timing: motion::Timing,
    start: Vec<u16>,
    factor: f64,
}

/// css-transitions-1 §3.1 Faster reversing of interrupted transitions: one that goes back to where the running one came from takes as much
/// less time as that one had not gone.
fn reverses(interpreter: &mut Interpreter<'_>, mem: &Mem, row: Value, way: &mut Way) {
    let store = interpreter.store;
    if text::units(store, mem, item(mem, row, runs::START)) != way.to {
        return;
    }
    let animation = item(mem, row, runs::ANIMATION);
    let effect = cell(mem, animation, of::EFFECT);
    let progress = (effect != Value::NULL).then(|| {
        let timing = super::timing(store, mem, effect);
        let at = super::at(interpreter, mem, animation, &timing);
        super::progress(interpreter, mem, effect, &at)
    });
    let old = item(mem, row, runs::FACTOR).as_number().expect("a number");
    let progress = progress.flatten().unwrap_or_default();
    way.factor = (progress * old + (1.0 - old)).abs().clamp(0.0, 1.0);
    way.timing.duration *= way.factor;
    if way.timing.delay < 0.0 {
        way.timing.delay *= way.factor;
    }
    way.start = text::units(store, mem, item(mem, row, runs::END));
}

/// Starts a transition of a property that began with others of its generation. Its row.
fn go(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    element: Ref<Node>,
    (name, generation): (Name, f64),
    way: &Way,
) -> Value {
    let store = interpreter.store;
    let property = store.text(name).to_string();
    let frame = |offset: f64, value: &[u16]| Frame {
        offset,
        easing: None,
        composite: None,
        values: vec![(property.clone(), Some(value.to_vec()))],
    };
    let frames = [frame(0.0, &way.from), frame(1.0, &way.to)];
    let linear: Vec<u16> = "linear".encode_utf16().collect();
    let keyframes = keyframes::of_rule(store, mem, &frames, &linear);
    let easing = text::of_units(mem, &way.timing.easing);
    let cells = vec![
        (effect::KEYFRAMES, keyframes),
        (
            effect::DURATION,
            Value::number(way.timing.duration.max(0.0)),
        ),
        (effect::DELAY, Value::number(way.timing.delay)),
        (effect::EASING, easing),
        (effect::FILL, Value::name(store.name("backwards").0)),
    ];
    let name = Value::name(name.0);
    let of = (name, generation);
    let animation = start(
        interpreter,
        mem,
        element,
        Home::CSSTransition,
        of,
        (cells, &Line::Document),
    );
    let [end, start] = [&way.to, &way.start].map(|value| text::of_units(mem, value));
    row(
        mem,
        [animation, name, end, start, Value::number(way.factor)],
    )
}

/// Whether somebody hears of the iterations of an animation: a frame for each is only for these.
pub(crate) fn hears_iterations(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    animation: Value,
) -> bool {
    let owner = cell(mem, animation, of::OWNER).as_object();
    let is_transition = cell(mem, animation, of::IS_TRANSITION) == Value::TRUE;
    let Some(owner) = owner.filter(|_| !is_transition) else {
        return false;
    };
    let kind = interpreter.store.name("animationiteration");
    let mut at = Some(owner);
    while let Some(r) = at {
        if target::hears_of(interpreter, mem, r, kind) {
            return true;
        }
        let node = mem.get(r);
        at = node.parent().some();
        if at.is_none() && node.is_a(Kind::Fragment) {
            at = node.host().some();
        }
    }
    let window = interpreter.intrinsic(mem, Intrinsic::Global);
    target::hears_of(interpreter, mem, window, kind)
}

/// css-animations-2 §5.1 and css-transitions-2 §5.1 "interval start" and "interval end".
fn interval(timing: &Timing) -> [f64; 2] {
    let active = timing.active();
    [-timing.delay, timing.end() - timing.delay].map(|at| at.min(active).max(0.0))
}

fn phase_of(v: Value) -> Phase {
    let all = [Phase::Idle, Phase::Before, Phase::Active, Phase::After];
    let own = all.into_iter().find(|of| Some(*of as i32) == v.as_int());
    own.expect("the number of a phase")
}

/// css-animations-2 §5.1 and css-transitions-2 §5.1 Event dispatch: the events of an animation of a style, by what it is now and was at the
/// last frame.
pub fn tell(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value) {
    if cell(mem, animation, of::OWNER) == Value::NULL {
        return;
    }
    let is_transition = cell(mem, animation, of::IS_TRANSITION) == Value::TRUE;
    let was = phase_of(cell(mem, animation, of::PHASE));
    let effect = cell(mem, animation, of::EFFECT);
    let timing = (effect != Value::NULL).then(|| super::timing(interpreter.store, mem, effect));
    let time = super::time(interpreter, mem, animation);
    let at = timing
        .as_ref()
        .map(|timing| super::at(interpreter, mem, animation, timing));
    let phase = match (&at, time) {
        (Some(at), _) => at.phase,
        (None, None) => Phase::Idle,
        (None, Some(time)) if time < 0.0 => Phase::Before,
        (None, Some(_)) => Phase::After,
    };
    let [starts, ends] = timing.as_ref().map_or([0.0; 2], interval);
    let iteration = at.and_then(|at| at.iteration);
    let counted = cell(mem, animation, of::ITERATION).as_number();
    let [run, start, end] = match is_transition {
        true => ["transitionrun", "transitionstart", "transitionend"],
        false => ["", "animationstart", "animationend"],
    };
    use Phase::{Active, After, Before, Idle};
    let told: &[(&str, f64)] = match (was, phase) {
        (Idle, Before) => &[(run, starts)],
        (Idle, Active) => &[(run, starts), (start, starts)],
        (Idle, After) => &[(run, starts), (start, starts), (end, ends)],
        (Before, Active) => &[(start, starts)],
        (Before, After) => &[(start, starts), (end, ends)],
        (Active, After) => &[(end, ends)],
        (Active, Before) => &[(end, starts)],
        (After, Active) => &[(start, ends)],
        (After, Before) => &[(start, ends), (end, starts)],
        (Active, Active) if !is_transition && iteration != counted => {
            let timing = timing.as_ref().expect("a phase of an effect");
            let (now, before) = (iteration.unwrap_or_default(), counted.unwrap_or_default());
            let boundary = if now < before { now + 1.0 } else { now };
            &[(
                "animationiteration",
                (boundary - timing.iteration_start) * timing.duration,
            )]
        }
        _ => &[],
    };
    let mut due = f64::NEG_INFINITY;
    for (kind, elapsed) in told.iter().filter(|(kind, _)| !kind.is_empty()) {
        let delay = timing.as_ref().map_or(0.0, |timing| timing.delay);
        let own = playback::origin_time(mem, animation, delay + elapsed);
        // One that has no time yet is told of as of now, and none before the one that it comes behind.
        due = due.max(own.unwrap_or_else(|| super::clock(interpreter, mem)));
        send(interpreter, mem, animation, kind, *elapsed, Some(due));
    }
    set(mem, animation, of::PHASE, Value::int(phase as i32));
    let iteration = iteration.unwrap_or_default();
    set(mem, animation, of::ITERATION, Value::number(iteration));
    if is_transition && phase == Phase::After {
        leave(interpreter, mem, animation);
    }
}

/// Whether the element of an animation was told that it began and not that it ended.
pub(crate) fn is_untold(mem: &Mem, animation: Value) -> bool {
    let phase = phase_of(cell(mem, animation, of::PHASE));
    let is_owned = cell(mem, animation, of::OWNER) != Value::NULL;
    is_owned && !matches!(phase, Phase::Idle | Phase::After)
}

/// A transition that is over runs no longer.
fn leave(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value) {
    let owner = cell(mem, animation, of::OWNER).as_object();
    let owner = owner.expect("the element of a transition");
    let mut all = rows(interpreter.store, mem, owner, TRANSITIONS);
    all.retain(|row| item(mem, *row, runs::ANIMATION) != animation);
    keep(interpreter, mem, owner, TRANSITIONS, all);
}

/// Something ends an animation before its time: "transitioncancel" and "animationcancel".
pub(crate) fn canceled(interpreter: &mut Interpreter<'_>, mem: &mut Mem, animation: Value) {
    if cell(mem, animation, of::OWNER) == Value::NULL {
        return;
    }
    let was = phase_of(cell(mem, animation, of::PHASE));
    let is_transition = cell(mem, animation, of::IS_TRANSITION) == Value::TRUE;
    if !matches!(was, Phase::Idle | Phase::After) {
        let effect = cell(mem, animation, of::EFFECT);
        let timing = (effect != Value::NULL).then(|| {
            let mut timing = super::timing(interpreter.store, mem, effect);
            timing.fill = Fill::Both;
            timing
        });
        let time = super::time(interpreter, mem, animation);
        let elapsed = timing.zip(time).map_or(0.0, |(timing, time)| {
            (time - timing.delay).clamp(0.0, timing.active())
        });
        let kind = match is_transition {
            true => "transitioncancel",
            false => "animationcancel",
        };
        let now = super::clock(interpreter, mem);
        send(interpreter, mem, animation, kind, elapsed, Some(now));
    }
    set(mem, animation, of::PHASE, Value::int(Phase::Idle as i32));
    if is_transition {
        leave(interpreter, mem, animation);
    }
}

fn send(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    animation: Value,
    kind: &str,
    elapsed: f64,
    due: Option<f64>,
) {
    let is_transition = cell(mem, animation, of::IS_TRANSITION) == Value::TRUE;
    let (home, of_name) = match is_transition {
        true => (Home::TransitionEvent, "propertyName"),
        false => (Home::AnimationEvent, "animationName"),
    };
    let name = cell(mem, animation, of::NAME);
    let given = [
        ("animation", animation),
        (of_name, name),
        ("elapsedTime", Value::number(elapsed / 1000.0)),
    ];
    let flags = flag::BUBBLES | flag::CANCELABLE;
    let event = event::create(interpreter, mem, home, kind, flags, &given);
    let owner = cell(mem, animation, of::OWNER);
    playback::tell(
        interpreter,
        mem,
        animation,
        (Value::object(event), owner),
        due,
    );
}
