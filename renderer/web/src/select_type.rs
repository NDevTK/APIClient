//! HTML §4.10.7 The select element, what a person does to one, as SelectType of Blink has it for a drop-down box (MenuListSelectType) and
//! for a list box (ListBoxSelectType), with TypeAhead for the letters that look for an option.
//!
//! Residual. Not covered: the option that the keys are at without selecting it (`:-internal-multi-select-focus`); a list box that goes to the
//! option which the page has selected as it is parsed; and one that scrolls on while the pointer is held beyond its edge. The next diffs build: that
//! mark of an option, the task of `comes_in_view` from the parser, and the scroll by the clock of the frames. Absence shows
//! as: a list box that begins at its first row whatever is selected.

use crate::control::{self, hold};
use crate::event;
use crate::member::{thread, web};
use crate::platform;
use crate::state::States;
use crate::target::OUTSIDE;
use crate::tasks;
use crate::view;
use crate::visit::Keys;
use renderer_css::resolver::rows;
use renderer_dom::node::{Changes, Node, of_value};
use renderer_dom::{Kind, Tree, shadow};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Early, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::property;
use renderer_js::text;
use renderer_layout::fields;
use renderer_layout::style::word;
use unicode::normal::{Form, normalized};

/// What the page hears of a choice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fires {
    Nothing,
    /// `change` alone, where nothing was told before.
    Change,
    /// `input` and then `change`.
    Both,
}

/// What a key does to a select that it goes to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does {
    Fires(Fires),
    /// HTML §4.10.22.2 "Implicit submission".
    Submits,
    /// Its list drops down: `picker::opens`.
    Opens,
}

/// What of the acts on a select outlasts them.
#[derive(Default)]
struct Kept {
    /// The two ends of the options that an act goes over.
    anchor: Option<Ref<Node>>,
    end: Option<Ref<Node>>,
    /// Whether these are selected by it.
    selects: bool,
    /// Whether the end went on by itself last, for a space to select it or not.
    is_apart: bool,
    /// What was selected as the anchor was set.
    before: Vec<bool>,
    /// What the page was told of last, or none where no act began.
    told: Option<Vec<bool>>,
    typed: Typed,
}

/// TypeAhead: the letters that look for an option, the time of the last, and whether they are one again and again.
#[derive(Default)]
pub struct Typed {
    pub text: String,
    pub at: f64,
    pub repeats: bool,
}

/// A mark for each option, as a text.
fn marks(mem: &mut Mem, all: &[bool]) -> Value {
    let all: String = all.iter().map(|is| if *is { '1' } else { '0' }).collect();
    text::of_str(mem, &all)
}

impl Kept {
    fn of(interpreter: &mut Interpreter<'_>, mem: &Mem, select: Ref<Node>) -> Kept {
        let key = thread(interpreter).choice;
        let Some(kept) = property::kept(interpreter.store, mem, select, key) else {
            return Kept::default();
        };
        let cells = *mem.get(Row::at(kept)).cells;
        let cell = |i: u32| cells.get(mem, i).expect("`keep` wrote each");
        let said = |i: u32| text::whole(interpreter.store, mem, cell(i)).to_string();
        let marks = |i: u32| said(i).bytes().map(|of| of == b'1').collect();
        let node = |i: u32| cell(i).as_object().map(|_| of_value(cell(i)));
        Kept {
            anchor: node(0),
            end: node(1),
            selects: cell(2) == Value::TRUE,
            before: marks(3),
            told: (cell(4) != Value::HOLE).then(|| marks(4)),
            typed: Typed {
                text: said(5),
                at: cell(6).as_number().expect("a time"),
                repeats: cell(7) == Value::TRUE,
            },
            is_apart: cell(8) == Value::TRUE,
        }
    }

    fn keep(self, interpreter: &mut Interpreter<'_>, mem: &mut Mem, select: Ref<Node>) {
        let node = |of: Option<Ref<Node>>| of.map_or(Value::NULL, Value::object);
        let before = marks(mem, &self.before);
        let told = self.told.map_or(Value::HOLE, |told| marks(mem, &told));
        let cells = [
            node(self.anchor),
            node(self.end),
            Value::boolean(self.selects),
            before,
            told,
            text::of_str(mem, &self.typed.text),
            Value::number(self.typed.at),
            Value::boolean(self.typed.repeats),
            Value::boolean(self.is_apart),
        ];
        let cells = List::default().extend(mem, cells);
        let row = Row::value(Row::of(mem, cells));
        let key = thread(interpreter).choice;
        platform::keep(interpreter, mem, select, key, row);
    }
}

/// How a press on an option goes with what is selected already.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// The option alone is, whatever was.
    Alone,
    /// All from the anchor to it.
    Range,
    /// It alone is another than it was.
    Beside,
}

/// The options of a select as an act finds them.
struct Options {
    select: Ref<Node>,
    is_multiple: bool,
    all: Vec<Ref<Node>>,
    /// Which are selected, and which were as it began.
    now: Vec<bool>,
    old: Vec<bool>,
    /// Those that are enabled and have a box.
    free: Vec<bool>,
}

impl Options {
    fn of(s: &mut Step<'_, '_>, select: Ref<Node>) -> Early<Options> {
        let store = s.interpreter.store;
        let states = States { store, mem: s.mem };
        let all = states.options(select);
        s.work.charge(all.len() as u64);
        let (now, is_multiple) = (
            states.selected(select, &all),
            states.has(select, "multiple"),
        );
        let is_open: Vec<bool> = all.iter().map(|r| !states.is_disabled(*r)).collect();
        let seen = view::asked(s, select, |view| {
            let mem = view.mem();
            let is_seen = |r: &Ref<Node>| {
                let parent = |r: &Ref<Node>| shadow::flat_parent(store, mem, *r);
                let mut around = std::iter::successors(Some(*r), parent);
                !around
                    .by_ref()
                    .take_while(|r| *r != select)
                    .any(|r| word(&view.style(r), "display") == "none")
            };
            all.iter().map(is_seen).collect::<Vec<bool>>()
        })?;
        let seen = seen.unwrap_or_else(|| vec![false; all.len()]);
        Ok(Options {
            select,
            is_multiple,
            old: now.clone(),
            now,
            free: is_open
                .iter()
                .zip(seen)
                .map(|(is, seen)| *is && seen)
                .collect(),
            all,
        })
    }

    fn place(&self, option: Option<Ref<Node>>) -> Option<usize> {
        self.all.iter().position(|r| Some(*r) == option)
    }

    /// Has the options be as the act left them.
    fn put(&self, s: &mut Step<'_, '_>) {
        if self.now == self.old {
            return;
        }
        if !self.is_multiple {
            let chosen = self.now.iter().position(|is| *is).map(|at| self.all[at]);
            let chosen: Vec<Ref<Node>> = chosen.into_iter().collect();
            return control::select(s.interpreter.store, s.mem, self.select, &chosen);
        }
        for (at, r) in self.all.iter().enumerate() {
            if self.now[at] != self.old[at] {
                hold(s.mem, *r, self.now[at], true);
            }
        }
        Changes::note(s.mem, self.select);
    }

    /// SelectType::NextValidOption: the first that is free so many items on or back from a place, or else the last one on the way. None is
    /// before the first and behind the last.
    fn next(
        &self,
        states: States<'_>,
        from: Option<usize>,
        is_on: bool,
        mut skip: i64,
    ) -> Option<usize> {
        // Among all items of the list, groups and lines too.
        let items: Vec<Ref<Node>> = (states.tree(self.select).skip(1))
            .filter(|r| {
                states.mem.get(*r).is_a(Kind::Element)
                    && states.is_one(*r, &["option", "optgroup", "hr"])
            })
            .collect();
        let start = from.and_then(|from| items.iter().position(|item| *item == self.all[from]));
        let edge = if is_on { -1 } else { items.len() as i64 };
        let start = start.map_or(edge, |at| at as i64);
        let by = if is_on { 1 } else { -1 };
        let (mut at, mut last) = (start + by, None);
        while let Some(item) = usize::try_from(at).ok().and_then(|at| items.get(at)) {
            skip -= 1;
            at += by;
            let option = self.place(Some(*item)).filter(|option| self.free[*option]);
            last = option.or(last);
            if option.is_some() && skip <= 0 {
                break;
            }
        }
        last
    }

    /// ListBoxSelectType::UpdateListBoxSelection.
    fn go_over(&mut self, kept: &Kept, is_alone: bool) {
        let place = |of| self.place(of).map_or(-1, |at| at as i64);
        let (anchor, end) = (place(kept.anchor), place(kept.end));
        for at in 0..self.all.len() {
            if !self.free[at] {
                continue;
            }
            self.now[at] = if (anchor.min(end)..=anchor.max(end)).contains(&(at as i64)) {
                kept.selects
            } else if is_alone {
                false
            } else {
                kept.before.get(at).copied().unwrap_or(false)
            };
        }
    }

    fn anchors(&self, kept: &mut Kept, at: Option<usize>) {
        kept.anchor = at.map(|at| self.all[at]);
        kept.before = self.now.clone();
    }

    /// ListBoxSelectType::UpdateSelectedState.
    fn press(&mut self, kept: &mut Kept, at: usize, mode: Mode) {
        kept.told = Some(self.now.clone());
        kept.selects = true;
        let mode = if self.is_multiple { mode } else { Mode::Alone };
        if self.now[at] && mode == Mode::Beside {
            kept.selects = false;
            self.now[at] = false;
        }
        if mode == Mode::Alone {
            self.now
                .iter_mut()
                .enumerate()
                .for_each(|(i, is)| *is &= i == at);
        }
        if self.place(kept.anchor).is_none() && mode != Mode::Beside {
            let first = self.now.iter().position(|is| *is);
            self.anchors(kept, first);
        }
        if self.free[at] {
            self.now[at] = true;
        }
        if self.place(kept.anchor).is_none() || mode != Mode::Range {
            self.anchors(kept, Some(at));
        }
        kept.end = Some(self.all[at]);
        self.go_over(kept, mode != Mode::Beside);
    }

    /// ListBoxSelectType::ListBoxOnChange.
    fn tells(&self, kept: &mut Kept) -> Fires {
        let told = kept.told.replace(self.now.clone());
        match told {
            Some(told) if told.len() == self.now.len() => match told == self.now {
                true => Fires::Nothing,
                false => Fires::Both,
            },
            _ => {
                kept.told = None;
                Fires::Change
            }
        }
    }

    /// HTMLSelectElement::SelectOption, which has no other be selected.
    fn choose(&mut self, kept: &mut Kept, at: usize) {
        self.now = (0..self.all.len()).map(|i| i == at).collect();
        self.anchors(kept, Some(at));
        kept.end = Some(self.all[at]);
    }
}

pub fn is_select(states: States<'_>, r: Ref<Node>) -> bool {
    states.is_one(r, &["select"])
}

/// The option that a pointer over this element is on, with the list box that it is in.
fn on(states: States<'_>, r: Ref<Node>) -> Option<(Ref<Node>, Ref<Node>)> {
    let around = std::iter::successors(Some(r), |r| {
        shadow::flat_parent(states.store, states.mem, *r)
    });
    let option = { around }.find(|r| states.is_one(*r, &["option"]))?;
    let select = states.select_of(option)?;
    let is_open = !states.is_menu(select) && !states.is_disabled(select);
    is_open.then_some((select, option))
}

/// The left button went down over this element, and what is there has the focus.
pub fn presses(s: &mut Step<'_, '_>, over: Ref<Node>, keys: Keys) -> Early<()> {
    let store = s.interpreter.store;
    let Some((select, option)) = on(States { store, mem: s.mem }, over) else {
        return Ok(());
    };
    let mut options = Options::of(s, select)?;
    let Some(at) = options.place(Some(option)).filter(|at| options.free[*at]) else {
        return Ok(());
    };
    let mut kept = Kept::of(s.interpreter, s.mem, select);
    let mode = match keys {
        Keys { shift: true, .. } => Mode::Range,
        Keys { control: true, .. } => Mode::Beside,
        _ => Mode::Alone,
    };
    options.press(&mut kept, at, mode);
    options.put(s);
    kept.keep(s.interpreter, s.mem, select);
    comes_in_view(s, select);
    Ok(())
}

/// The pointer goes over this element with the left button down.
pub fn drags(s: &mut Step<'_, '_>, over: Ref<Node>) -> Early<()> {
    let store = s.interpreter.store;
    let Some((select, option)) = on(States { store, mem: s.mem }, over) else {
        return Ok(());
    };
    let mut kept = Kept::of(s.interpreter, s.mem, select);
    if kept.told.is_none() || kept.end == Some(option) {
        return Ok(());
    }
    let mut options = Options::of(s, select)?;
    let at = options.place(Some(option)).expect("one of its options");
    if options.is_multiple {
        if options.place(kept.anchor).is_none() {
            return Ok(());
        }
        kept.end = Some(option);
        options.go_over(&kept, false);
    } else {
        options.anchors(&mut kept, Some(at));
        kept.end = Some(option);
        options.go_over(&kept, true);
    }
    options.put(s);
    kept.keep(s.interpreter, s.mem, select);
    comes_in_view(s, select);
    Ok(())
}

/// It went up over this element: the select that the page hears of, if it does.
pub fn releases(s: &mut Step<'_, '_>, over: Ref<Node>) -> Early<Option<(Ref<Node>, Fires)>> {
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    let parent = |r: &Ref<Node>| shadow::flat_parent(states.store, states.mem, *r);
    let mut around = std::iter::successors(Some(over), parent);
    let Some(select) = around.find(|r| is_select(states, *r)) else {
        return Ok(None);
    };
    let mut kept = Kept::of(s.interpreter, s.mem, select);
    if kept.told.is_none() {
        return Ok(None);
    }
    let options = Options::of(s, select)?;
    let fires = options.tells(&mut kept);
    kept.keep(s.interpreter, s.mem, select);
    Ok(Some((select, fires)))
}

/// A key went down on a select that is enabled, or none where that does nothing to it.
pub fn keydown(
    s: &mut Step<'_, '_>,
    select: Ref<Node>,
    key: &str,
    keys: Keys,
) -> Early<Option<Does>> {
    let store = s.interpreter.store;
    let is_menu = States { store, mem: s.mem }.is_menu(select);
    let Keys {
        alt,
        control,
        meta,
        shift,
    } = keys;
    // LayoutThemeLinux: `PopsMenuByAltDownUpOrF4Key`.
    let is_arrow = matches!(key, "ArrowDown" | "ArrowUp");
    if is_menu && (key == "F4" || alt && is_arrow) {
        return Ok(Some(Does::Opens));
    }
    if is_menu && (alt || control || meta || shift) {
        return Ok(None);
    }
    if key == " " && control && !is_menu {
        return toggles(s, select);
    }
    // How far, whichever way: to the next, by a page, or to an end.
    let (is_on, skip) = match key {
        "ArrowDown" => (true, 1),
        "ArrowUp" => (false, 1),
        "ArrowRight" if is_menu => (true, 1),
        "ArrowLeft" if is_menu => (false, 1),
        "PageDown" => (true, 3),
        "PageUp" => (false, 3),
        "Home" => (true, 0),
        "End" => (false, 0),
        _ => return Ok(None),
    };
    let mut options = Options::of(s, select)?;
    let mut kept = Kept::of(s.interpreter, s.mem, select);
    let states = States { store, mem: s.mem };
    let selected = |is_on: bool| match is_on {
        true => options.now.iter().rposition(|is| *is),
        false => options.now.iter().position(|is| *is),
    };
    let from = match is_menu {
        true => selected(false),
        false => options.place(kept.end).or_else(|| selected(is_on)),
    };
    let size = rows(store, s.mem, select).unwrap_or(1);
    let to = match (from, skip) {
        (_, 0) => options.next(states, None, is_on, 1),
        (None, _) if !is_on && is_menu => None,
        (None, 3) if !is_on => options.next(states, None, is_on, i64::MAX),
        (_, 3) if !is_menu => options.next(states, from, is_on, i64::from(size) - 1),
        _ => options.next(states, from, is_on, skip),
    };
    let Some(to) = to else {
        return Ok(Some(Does::Fires(Fires::Nothing)));
    };
    if is_menu {
        options.choose(&mut kept, to);
        options.put(s);
        let is_same = options.now == options.old;
        return Ok(Some(Does::Fires(if is_same {
            Fires::Nothing
        } else {
            Fires::Both
        })));
    }
    kept.told = Some(options.now.clone());
    kept.end = Some(options.all[to]);
    kept.is_apart = options.is_multiple && control;
    let mut fires = Fires::Nothing;
    if !kept.is_apart || shift {
        kept.selects = true;
        let is_alone = !(options.is_multiple && shift);
        if is_alone {
            options.now.fill(false);
        }
        if is_alone || options.place(kept.anchor).is_none() {
            options.anchors(&mut kept, Some(to));
        }
        options.go_over(&kept, is_alone);
        fires = options.tells(&mut kept);
        options.put(s);
    }
    kept.keep(s.interpreter, s.mem, select);
    comes_in_view(s, select);
    Ok(Some(Does::Fires(fires)))
}

/// ListBoxSelectType::ToggleSelection, of the option that the keys are at: none where there is no such, or one may be selected alone.
fn toggles(s: &mut Step<'_, '_>, select: Ref<Node>) -> Early<Option<Does>> {
    let mut kept = Kept::of(s.interpreter, s.mem, select);
    let mut options = Options::of(s, select)?;
    let end = options.place(kept.end).filter(|_| options.is_multiple);
    let Some(end) = end else {
        return Ok(None);
    };
    options.press(&mut kept, end, Mode::Beside);
    let fires = options.tells(&mut kept);
    options.put(s);
    kept.keep(s.interpreter, s.mem, select);
    comes_in_view(s, select);
    Ok(Some(Does::Fires(fires)))
}

/// `keypress` of a character on a select that is enabled.
pub fn keypress(
    s: &mut Step<'_, '_>,
    select: Ref<Node>,
    text: &str,
    keys: Keys,
) -> Early<Option<Does>> {
    let Some(typed) = text.chars().next() else {
        return Ok(None);
    };
    if typed == '\r' || typed == '\n' {
        return Ok(Some(Does::Submits));
    }
    let store = s.interpreter.store;
    let is_menu = States { store, mem: s.mem }.is_menu(select);
    let mut kept = Kept::of(s.interpreter, s.mem, select);
    let now = s.interpreter.now(s.mem);
    let is_going = kept.typed.is_going(now);
    let mut options = Options::of(s, select)?;
    if typed == ' ' && is_menu && !is_going {
        return Ok(Some(Does::Opens));
    }
    if typed == ' ' && !is_menu && kept.is_apart {
        return toggles(s, select);
    }
    if keys.control || keys.alt || keys.meta || typed.is_control() {
        return Ok(None);
    }
    let states = States { store, mem: s.mem };
    let label = |at: usize| {
        let option = Some(options.all[at]).filter(|r| !states.is_disabled(*r))?;
        let label = fields::label(states.store, states.mem, option);
        Some(String::from_utf16_lossy(&label))
    };
    let now_at = options.now.iter().position(|is| *is).unwrap_or(0);
    let all = (options.all.len(), now_at);
    let found = kept.typed.look(all, &label, (typed, is_going, now));
    let mut fires = Fires::Nothing;
    if let Some(at) = found {
        options.choose(&mut kept, at);
        options.put(s);
        fires = match is_menu {
            true if options.now == options.old => Fires::Nothing,
            true => Fires::Both,
            false => options.tells(&mut kept),
        };
    }
    kept.keep(s.interpreter, s.mem, select);
    if !is_menu {
        comes_in_view(s, select);
    }
    Ok(Some(Does::Fires(fires)))
}

/// kTypeAheadTimeout: how long the letters before one count with it, in milliseconds.
const SESSION: f64 = 1000.0;

/// A text for the search, without its accents and in one case.
fn folded(text: &str) -> String {
    let whole = normalized(text.chars().map(u32::from), Form::Nfd);
    let whole = whole.into_iter().filter_map(char::from_u32);
    let whole = whole.filter(|c| !matches!(c, '\u{300}'..='\u{36F}'));
    whole.flat_map(char::to_lowercase).collect()
}

impl Typed {
    /// Whether a letter at this time comes to those before it.
    pub fn is_going(&self, now: f64) -> bool {
        !self.text.is_empty() && now - self.at <= SESSION
    }

    /// TypeAhead::HandleEvent: the next behind the one that is selected whose label begins with what was typed. `label`: none for one that
    /// cannot be chosen.
    pub fn look(
        &mut self,
        (count, selected): (usize, usize),
        label: &dyn Fn(usize) -> Option<String>,
        (typed, is_going, now): (char, bool, f64),
    ) -> Option<usize> {
        if !is_going {
            self.text.clear();
        }
        let is_again = self.repeats && self.text.ends_with(typed);
        self.text.push(typed);
        self.at = now;
        let (wanted, from) = if is_again {
            (typed.to_string(), 1)
        } else {
            self.repeats = self.text.chars().count() == 1;
            (self.text.clone(), usize::from(self.repeats))
        };
        let wanted = folded(&wanted);
        let mut all = (0..count).map(|i| (selected + from + i) % count);
        all.find(|at| {
            label(*at).is_some_and(|label| folded(label.trim_start()).starts_with(&wanted))
        })
    }
}

/// ListBoxSelectType::ScrollToOption: a task of its own has the end of what an act on a list box went over be seen there.
/// ListBoxSelectType::DidSelectOption: something else than an act of the person on the list box has selected this option of it. The keys go on from
/// there, and it comes into view. `is_alone`: none beside it is selected.
pub fn is_chosen(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    option: Ref<Node>,
    is_alone: bool,
) {
    let store = interpreter.store;
    let states = States { store, mem };
    let select = states.select_of(option);
    let Some(select) = select.filter(|select| !states.is_menu(*select)) else {
        return;
    };
    let is_alone = is_alone || !states.has(select, "multiple");
    let options = states.options(select);
    let now = states.selected(select, &options);
    let mut kept = Kept::of(interpreter, mem, select);
    if is_alone || kept.anchor.is_none() {
        (kept.anchor, kept.before) = (Some(option), now);
    }
    if is_alone || kept.end.is_none() {
        kept.end = Some(option);
    }
    kept.keep(interpreter, mem, select);
    let machine = web(store).choice_shows;
    tasks::queue(interpreter, mem, machine, [Value::object(select)]);
}

fn comes_in_view(s: &mut Step<'_, '_>, select: Ref<Node>) {
    let machine = web(s.interpreter.store).choice_shows;
    tasks::queue(s.interpreter, s.mem, machine, [Value::object(select)]);
}

/// The machine that has the page hear of a choice in the select `A`: with true in `B` of `input` too, and of `change`.
pub fn tells(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    let select = s.at(A);
    let fires = |s: &mut Step<'_, '_>, kind: &str, flags: u16, then: i32| {
        let home = Home::Event;
        let event = event::create(s.interpreter, s.mem, home, kind, flags, &[]);
        let given = [Value::object(event), select, Value::int(OUTSIDE)];
        s.run(web(s.interpreter.store).dispatch, given, GOT, then)
    };
    let bubbles = event::flag::BUBBLES;
    match s.stage() {
        0 if s.at(B) == Value::TRUE => fires(s, "input", bubbles | event::flag::COMPOSED, 1),
        0 | 1 => fires(s, "change", bubbles, 2),
        _ => Next::Return(Value::UNDEFINED),
    }
}

/// The option at the end of what the last act on a list box went over comes into view in it: the machine's `A` is the select.
pub fn shows_end(s: &mut Step<'_, '_>) -> Next {
    let select = s.object(A);
    let kept = Kept::of(s.interpreter, s.mem, select);
    let states = States {
        store: s.interpreter.store,
        mem: s.mem,
    };
    let is_there = |end: &Ref<Node>| states.select_of(*end) == Some(select);
    match kept.end.filter(is_there) {
        Some(end) if !states.is_menu(select) => {
            view::bring(s, end, "instant", ["nearest"; 2], true)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}
