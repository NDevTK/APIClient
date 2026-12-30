//! The person fills the fields that stand together, and sends them with a button of theirs or with the key Enter: for a driver that looks for
//! what a page does then. What a field is given is a source of its own by the field's name, "typed in <name>" or "chosen in <name>", with the
//! patterns that say which texts pass the field's own validation (HTML §4.10.21), so that a page which asks for another text finds one that
//! a person can give.
//!
//! Residual. Not covered: a person who gives what the form refuses, or who leaves a field that has to be filled; the characters of a text one
//! by one, which come here as the one entry that an input method commits, with `keydown` and `keyup` of "Unidentified"; the bounds of a number
//! and a `maxlength` over `COUNTED` as patterns; a field in a shadow tree, of `contenteditable`, of files, and a select of several. The next
//! diff builds the text that a form refuses, as an arm of the form's own check. Absence shows as: a message of the page's own for a wrong
//! entry that no path comes to.

use crate::control;
use crate::editing::frame_selection;
use crate::event;
use crate::focus;
use crate::keys;
use crate::member::web;
use crate::select_type;
use crate::state::States;
use crate::target::OUTSIDE;
use crate::typing;
use crate::validity;
use crate::window;
use renderer_dom::focus as kept;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step};
use renderer_js::matching;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::pattern;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use renderer_js::unknown::example;
use std::collections::{HashMap, HashSet};

/// What a name of these sources begins with.
pub const TYPED: &str = "typed in ";
pub const CHOSEN: &str = "chosen in ";

/// The longest `maxlength` that a pattern counts.
const COUNTED: usize = 64;

/// How the person gives a field what it lacks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Text,
    /// Of a field of a date or a time.
    Moment,
    /// An option of a select.
    Choice,
    /// A box that has to be ticked, which they click.
    Tick,
}

pub struct Field {
    pub at: Ref<Node>,
    pub sort: Sort,
    /// The name of the source.
    pub source: Name,
    pub offers: Option<Offers>,
}

/// What a control offers a person to choose from: the options of a select, or of the `datalist` of a field.
///
/// Residual. Not covered: the radio buttons of a group, whose value is no source. The next diff builds: the read of a form's entry of one as
/// "chosen in <name>". Absence shows as: a field of a request with the one value of the button that is checked.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Offers {
    /// The value and the label of each that is not disabled, `OFFERED` at the most.
    pub options: Vec<(String, String)>,
    /// Whether a person can give the field another value too, or there are more.
    pub is_free: bool,
}

/// How many options of one control are told: a person reads a list of so many, and no longer one.
pub const OFFERED: usize = 256;

/// The fields of a form, or those that stand with the same buttons in none.
pub struct Group {
    pub fields: Vec<Field>,
    /// Those that submit the form, or where it has none all of them.
    pub buttons: Vec<Ref<Node>>,
}

/// What the person would give the element, if it is a field that lacks something.
fn sort(states: States<'_>, r: Ref<Node>) -> Option<Sort> {
    if states.is_disabled(r) || states.is_locked(r) {
        return None;
    }
    if select_type::is_select(states, r) {
        let is_given = states.held(r).is_some_and(|held| held.value != Value::HOLE);
        let is_one = !is_given && !states.has(r, "multiple") && choice(states, r).is_some();
        return is_one.then_some(Sort::Choice);
    }
    if states.is_input(r, &["checkbox", "radio"]) {
        let misses = states.problems(r) & validity::flag::VALUE_MISSING != 0;
        return misses.then_some(Sort::Tick);
    }
    if states.temporal(r).is_some() {
        return states.input_value(r).is_empty().then_some(Sort::Moment);
    }
    let is_empty = || states.written_in(r).is_empty();
    (typing::is_open(states, r) && is_empty()).then_some(Sort::Text)
}

/// The options that a person can choose, by their values.
fn choices(states: States<'_>, select: Ref<Node>) -> Vec<(Ref<Node>, String)> {
    let options = states.options(select).into_iter();
    let free = options.filter(|r| !states.is_disabled(*r));
    let all = free.map(|r| (r, states.option_value(r)));
    all.filter(|(_, value)| !value.is_empty()).collect()
}

fn offers(states: States<'_>, r: Ref<Node>, sort: Sort) -> Option<Offers> {
    let all = match sort {
        Sort::Choice => choices(states, r),
        Sort::Text | Sort::Moment => {
            let list = states.suggestions(r)?;
            let options = states.tree(list).filter(|r| states.is_one(*r, &["option"]));
            let free = options.filter(|r| !states.is_disabled(*r));
            free.map(|r| (r, states.option_value(r))).collect()
        }
        Sort::Tick => return None,
    };
    let is_free = sort != Sort::Choice || all.len() > OFFERED;
    let label = |r: Ref<Node>| {
        let own = states.text(r, "label").filter(|own| !own.is_empty());
        own.unwrap_or_else(|| states.option_text(r))
    };
    let options = all.into_iter().take(OFFERED);
    Some(Offers {
        options: options.map(|(r, value)| (value, label(r))).collect(),
        is_free,
    })
}

/// The value that the select has, or else the first that it can have.
fn choice(states: States<'_>, select: Ref<Node>) -> Option<String> {
    let options = states.options(select);
    let selected = states.selected(select, &options);
    let place = selected.iter().position(|is| *is);
    let value = place.map(|place| states.option_value(options[place]));
    let value = value.filter(|value| !value.is_empty());
    value.or_else(|| Some(choices(states, select).into_iter().next()?.1))
}

fn is_button(states: States<'_>, r: Ref<Node>) -> bool {
    let is_role = || states.text(r, "role").is_some_and(|role| role == "button");
    match states.is_one(r, &["button"]) {
        true => states.button_type(r) != "reset",
        false => states.is_input(r, &["submit", "button", "image"]) || is_role(),
    }
}

/// What the page calls the field, the names of its code first. `labels`: the text of each label by the `id` that it is for.
fn name_of(states: States<'_>, r: Ref<Node>, labels: &HashMap<String, String>) -> String {
    let id = states.text(r, "id");
    let is_word = |id: &String| {
        id.chars()
            .all(|c| c.is_ascii_alphabetic() || "-_".contains(c))
    };
    let around = || {
        let label = states
            .ancestors(r)
            .find(|r| states.is_one(*r, &["label"]))?;
        Some(states.option_text(label))
    };
    let whole = |text: Option<String>| {
        let text = text?;
        let text = text.trim().trim_end_matches([':', '*', ' ']);
        (!text.is_empty()).then(|| text.to_owned())
    };
    whole(states.text(r, "name"))
        .or_else(|| whole(id.clone().filter(is_word)))
        .or_else(|| whole(states.text(r, "aria-label")))
        .or_else(|| whole(labels.get(id.as_ref()?).cloned()))
        .or_else(|| whole(around()))
        .or_else(|| whole(states.text(r, "placeholder")))
        .unwrap_or_else(|| match states.is_one(r, &["input"]) {
            true => states.input_type(r),
            false => "a field".to_owned(),
        })
}

/// The groups of the document that lack something a person gives, in the order of the tree. `numbers`: how many fields of each name there were in the documents
/// before it.
pub fn groups(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    numbers: &mut HashMap<String, u32>,
) -> Vec<Group> {
    let store: &Store = interpreter.store;
    let states = States { store, mem };
    let document = window::document(interpreter, mem);
    let (mut fields, mut buttons, mut labels) = (Vec::new(), Vec::new(), HashMap::new());
    for r in states.tree(document) {
        if !mem.get(r).is_a(Kind::Element) {
            continue;
        }
        if let Some(sort) = sort(states, r) {
            fields.push((r, sort));
        } else if is_button(states, r) {
            buttons.push(r);
        } else if states.is_one(r, &["label"])
            && let Some(id) = states.text(r, "for")
        {
            labels.entry(id).or_insert_with(|| states.option_text(r));
        }
    }
    let (in_form, free): (Vec<_>, Vec<_>) = { buttons }
        .into_iter()
        .map(|r| (r, states.form(r)))
        .partition(|(_, form)| form.is_some());
    // What a button without a form stands in.
    let mut around = HashSet::new();
    for (button, _) in &free {
        for r in states.ancestors(*button) {
            if !around.insert(r) {
                break;
            }
        }
    }
    let mut groups: Vec<(Option<Ref<Node>>, bool, Group)> = Vec::new();
    for (r, sort) in fields {
        let form = states.form(r);
        let near = || states.ancestors(r).find(|r| around.contains(r));
        let of = form.or_else(near);
        let is_same = |at: Ref<Node>| Some(at) == of || states.ancestors(r).any(|r| r == at);
        let at = groups.iter().position(|(of, is_form, _)| {
            *is_form == form.is_some() && of.map_or(near().is_none(), is_same)
        });
        let at = at.unwrap_or_else(|| {
            let buttons = match form {
                Some(form) => {
                    let own = in_form.iter().filter(|(_, of)| *of == Some(form));
                    let own: Vec<Ref<Node>> = own.map(|(r, _)| *r).collect();
                    let submits = own.iter().copied().filter(|r| states.submits(*r));
                    let submits: Vec<Ref<Node>> = submits.collect();
                    if submits.is_empty() { own } else { submits }
                }
                None => {
                    let is_in = |button: Ref<Node>| states.ancestors(button).any(|r| Some(r) == of);
                    let own = free.iter().map(|(r, _)| *r);
                    own.filter(|r| is_in(*r)).collect()
                }
            };
            let fields = Vec::new();
            groups.push((of, form.is_some(), Group { fields, buttons }));
            groups.len() - 1
        });
        let fields = &mut groups[at].2.fields;
        let beside = |of: &Field| of.sort == Sort::Tick && states.group(r).contains(&of.at);
        if states.is_input(r, &["radio"]) && fields.iter().any(beside) {
            continue;
        }
        let name = name_of(states, r, &labels);
        let number = numbers.entry(name.clone()).or_insert(0);
        *number += 1;
        let begin = if sort == Sort::Choice { CHOSEN } else { TYPED };
        let source = match number {
            1 => store.name(&format!("{begin}{name}")),
            number => store.name(&format!("{begin}{name} {number}")),
        };
        fields.push(Field {
            at: r,
            sort,
            source,
            offers: offers(states, r, sort),
        });
    }
    let lacks = |of: &Field| {
        let (is_choice, r) = (of.sort == Sort::Choice, of.at);
        let options = || states.options(r);
        let has_one = || {
            let options = options();
            let selected = states.selected(r, &options);
            let mut all = options.iter().zip(selected);
            all.any(|(r, is)| is && !states.option_value(*r).is_empty())
        };
        !is_choice || !has_one()
    };
    groups
        .into_iter()
        .map(|(.., group)| group)
        .filter(|group| group.fields.iter().any(lacks))
        .collect()
}

/// The fields as the machine has them.
pub fn given(mem: &mut Mem, fields: &[(Ref<Node>, Name)]) -> Value {
    let cells = fields
        .iter()
        .flat_map(|(r, source)| [Value::object(*r), Value::name(source.0)]);
    let cells: Vec<Value> = cells.collect();
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

/// The patterns that the texts match which pass the field's own validation, each with its flags.
fn patterns(states: States<'_>, r: Ref<Node>, sort: Sort) -> Vec<(String, &'static str)> {
    let is_needed = states.has(r, "required");
    let whole = |of: &str| match is_needed {
        true => format!("^(?:{of})$"),
        false => format!("^(?:{of})?$"),
    };
    const DAY: &str = "[0-9]{4}-(?:0[1-9]|1[0-2])-(?:0[1-9]|1[0-9]|2[0-8])";
    const TIME: &str = "(?:[01][0-9]|2[0-3]):[0-5][0-9]";
    if sort == Sort::Choice {
        let escaped = |text: String| {
            let units = text.chars().map(|c| match c.is_ascii_punctuation() {
                true => format!("\\{c}"),
                false => c.to_string(),
            });
            units.collect::<String>().replace('\n', "\\n")
        };
        let all = choices(states, r).into_iter();
        let all: Vec<String> = all.map(|(_, value)| escaped(value)).collect();
        return vec![(format!("^(?:{})$", all.join("|")), "")];
    }
    let kind = states.input_type(r);
    let is_input = states.is_one(r, &["input"]);
    let mut all = Vec::new();
    let number = || {
        let is_whole = |of: f64| of.fract() == 0.0;
        let step = states.step(r);
        let sign = match states.bounds(r)[0] {
            Some(least) if least >= 0.0 => "",
            _ => "-?",
        };
        match step.is_some_and(|(step, base)| is_whole(step) && is_whole(base)) {
            true => format!("{sign}[0-9]+"),
            false => format!("{sign}[0-9]+(?:\\.[0-9]+)?"),
        }
    };
    match &kind[..] {
        _ if !is_input => {}
        "email" if !states.has(r, "multiple") => {
            all.push((whole(&validity::EMAIL[1..validity::EMAIL.len() - 1]), ""));
        }
        "url" => {
            const URL: &str = "https?:\\/\\/[a-z0-9\\-]+(?:\\.[a-z0-9\\-]+)*(?::[0-9]+)?\\/[!-~]*";
            all.push((whole(URL), ""));
        }
        "number" => all.push((whole(&number()), "")),
        "date" => all.push((whole(DAY), "")),
        "month" => all.push((whole("[0-9]{4}-(?:0[1-9]|1[0-2])"), "")),
        "week" => all.push((whole("[0-9]{4}-W(?:0[1-9]|[1-4][0-9]|5[0-2])"), "")),
        "time" => all.push((whole(TIME), "")),
        "datetime-local" => all.push((whole(&format!("{DAY}T{TIME}")), "")),
        _ => all.push(("^[^\\n\\r]*$".to_owned(), "")),
    }
    if let Some(given) = states.own_pattern(r, &kind) {
        all.push((whole(&given), "v"));
    }
    let length = |name: &str| states.text(r, name)?.trim().parse::<usize>().ok();
    let least = length("minlength").unwrap_or(0).max(1);
    let most = length("maxlength").filter(|most| (least..=COUNTED).contains(most));
    if is_needed || least > 1 || most.is_some() {
        let most = most.map_or(String::new(), |most| most.to_string());
        all.push((whole(&format!("[^]{{{least},{most}}}")), ""));
    }
    all
}

/// A text for the field that a person might give it, or none where nothing here says one that all its patterns take.
fn proposed(states: States<'_>, r: Ref<Node>, all: &[(String, &'static str)]) -> Option<String> {
    let store = states.store;
    if select_type::is_select(states, r) {
        return choice(states, r);
    }
    let kind = states.input_type(r);
    let mut texts: Vec<String> = Vec::new();
    if let Some(list) = states.suggestions(r) {
        let options = states.tree(list).filter(|r| states.is_one(*r, &["option"]));
        texts.extend(options.map(|r| states.option_value(r)).next());
    }
    // What stands in the place of a text shows its form where that is asked for, and else says what the field is for.
    if matches!(&kind[..], "email" | "url" | "tel") || states.has(r, "pattern") {
        texts.extend(states.text(r, "placeholder").map(|of| of.trim().to_owned()));
    }
    let first = match &kind[..] {
        _ if !states.is_one(r, &["input"]) => "",
        "email" => "name@example.com",
        "url" => "https://example.com/",
        "tel" => "+12025550123",
        "password" => "Passw0rd!1",
        "number" => "1",
        "date" => "2026-01-15",
        "month" => "2026-01",
        "week" => "2026-W03",
        "time" => "09:30",
        "datetime-local" => "2026-01-15T09:30",
        _ => "",
    };
    if let Some(number) = control::to_number(&kind, first) {
        let [least, most] = states.bounds(r);
        let is_in = |of: &f64| {
            least.is_none_or(|least| *of >= least) && most.is_none_or(|most| *of <= most)
        };
        let near = [Some(number), least, most].into_iter().flatten();
        let near = near.filter(is_in).flat_map(|of| {
            let steps = control::stepped_near(states, r, of).unwrap_or([of; 2]);
            steps.into_iter().filter(is_in)
        });
        texts.extend({ near }.next().map(|of| control::of_number(&kind, of)));
    }
    texts.push(first.to_owned());
    let is_one = |text: &String| {
        let text = text.as_str().into();
        let passes = |(source, flags): &(String, &str)| {
            matching::at_once(store, pattern::ready(store, source, flags), &text, 0)
        };
        all.iter().all(passes)
    };
    texts
        .into_iter()
        .filter(|text| !text.is_empty())
        .find(is_one)
}

/// UI Events §3.6.1 KeyboardEvent, as Chrome has it where an input method writes a text whole.
fn unidentified(s: &mut Step<'_, '_>, kind: &str) -> Value {
    let store: &Store = s.interpreter.store;
    let given = [
        ("key", Value::name(store.name("Unidentified").0)),
        ("keyCode", Value::int(229)),
    ];
    let flags = event::flag::BUBBLES | event::flag::CANCELABLE | event::flag::COMPOSED;
    fires(s, Home::KeyboardEvent, kind, flags, &given)
}

/// Input Events 2 §4.1.1, for a text that is entered.
fn entered(s: &mut Step<'_, '_>, kind: &str, flags: u16, data: Value) -> Value {
    let store: &Store = s.interpreter.store;
    let given = [
        ("inputType", Value::name(store.name("insertText").0)),
        ("data", data),
    ];
    let flags = flags | event::flag::BUBBLES | event::flag::COMPOSED;
    fires(s, Home::InputEvent, kind, flags, &given)
}

fn fires(
    s: &mut Step<'_, '_>,
    home: Home,
    kind: &str,
    flags: u16,
    more: &[(&str, Value)],
) -> Value {
    let view = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
    let mut given = vec![("view", view)];
    given.extend(more);
    let event = event::create(s.interpreter, s.mem, home, kind, flags, &given);
    Value::object(event)
}

/// The person fills the fields in `A`, as `given` wrote them, and clicks the button in `B`, or presses Enter in the last text for a hole.
pub fn fills(s: &mut Step<'_, '_>) -> Next {
    /// The number of the field.
    const AT: usize = OWN;
    const GOT: usize = OWN + 1;
    const TEXT: usize = OWN + 2;
    /// The last field that a text was typed in.
    const LAST: usize = OWN + 3;
    const NEXT: i32 = 1;
    const HAS: i32 = 2;
    const DOWN: i32 = 3;
    const READ: i32 = 4;
    const BEFORE: i32 = 5;
    const WROTE: i32 = 6;
    const TOLD: i32 = 7;
    const LEAVES: i32 = 8;
    const PRESSES: i32 = 9;
    const GOES_UP: i32 = 10;
    const DONE: i32 = 11;
    let store: &Store = s.interpreter.store;
    let dispatch = web(store).dispatch;
    if s.stage() == 0 {
        window::touches(s.interpreter, s.mem);
        s.set(AT, Value::int(0));
        s.set(LAST, Value::HOLE);
        return s.to(NEXT);
    }
    let at = s.at(AT).as_int().expect("the number of a field");
    let cells = *s.mem.get(s.row(A)).cells;
    let cell = |s: &Step<'_, '_>, i: i32| cells.get(s.mem, (2 * at + i) as u32);
    let Some(field) = cell(s, 0) else {
        return match s.stage() {
            NEXT => s.to(LEAVES),
            LEAVES => {
                let to = if s.at(B) == Value::HOLE { LAST } else { B };
                if s.at(to) == Value::HOLE {
                    return Next::Return(Value::UNDEFINED);
                }
                let given = [s.at(to), Value::int(focus::SCROLLS)];
                s.run(web(store).refocus, given, GOT, PRESSES)
            }
            PRESSES | GOES_UP if s.at(B) == Value::HOLE => {
                let is_down = s.stage() == PRESSES;
                let given = [keys::enter(store, s.mem, is_down)];
                let then = if is_down { GOES_UP } else { DONE };
                s.run(web(store).types, given, GOT, then)
            }
            PRESSES => {
                let r = s.object(B);
                let states = States { store, mem: s.mem };
                if states.is_disabled(r) || !node::is_connected(s.mem, r) {
                    return Next::Return(Value::UNDEFINED);
                }
                s.run_last(web(store).clicked, [Value::object(r)])
            }
            _ => Next::Return(Value::UNDEFINED),
        };
    };
    let r = node::of_value(field);
    let source = cell(s, 1).expect("each has a source");
    if s.stage() == READ {
        // The text, each unit of which says that it is from the source.
        let given = example(s.mem, s.at(TEXT)).filter(|v| text::is_text(*v));
        s.set(TEXT, given.unwrap_or(Value::name(Name::EMPTY.0)));
    }
    let states = States { store, mem: s.mem };
    let sort = sort(states, r).filter(|_| node::is_connected(s.mem, r));
    let goes_on = |s: &mut Step<'_, '_>| {
        s.set(AT, Value::int(at + 1));
        s.to(NEXT)
    };
    match (s.stage(), sort) {
        (WROTE, _) => {
            let up = unidentified(s, "keyup");
            s.run(dispatch, [up, field, Value::int(OUTSIDE)], GOT, TOLD)
        }
        (TOLD, _) | (_, None) => goes_on(s),
        (NEXT, Some(Sort::Tick)) => {
            s.set(AT, Value::int(at + 1));
            keys::clicks(s, r, GOT, NEXT)
        }
        (NEXT, _) => {
            let given = [field, Value::int(focus::SCROLLS)];
            s.run(web(store).refocus, given, GOT, HAS)
        }
        (HAS, Some(sort)) => {
            let document = window::document(s.interpreter, s.mem);
            if kept::focused(s.mem, document) != Some(r) {
                return goes_on(s);
            }
            if sort == Sort::Choice {
                return s.to(DOWN);
            }
            let down = unidentified(s, "keydown");
            s.run(dispatch, [down, field, Value::int(OUTSIDE)], GOT, DOWN)
        }
        (DOWN, Some(sort)) => {
            let patterns = patterns(states, r, sort);
            let proposed = proposed(states, r, &patterns).unwrap_or_default();
            let of = |of: &str| Value::name(store.name(of).0);
            let cells: Vec<Value> = patterns
                .iter()
                .flat_map(|(source, flags)| [of(source), of(flags)])
                .collect();
            let cells = List::default().extend(s.mem, cells);
            let patterns = Row::value(Row::of(s.mem, cells));
            let given = [source, of(&proposed), patterns];
            s.run(Machine::ReadSource, given, TEXT, READ)
        }
        (READ, Some(Sort::Choice)) => {
            let given = s.at(TEXT);
            let text = text::whole(store, s.mem, given).to_string();
            let options = choices(states, r);
            let Some((option, _)) = options.into_iter().find(|(_, value)| *value == text) else {
                return goes_on(s);
            };
            let is_other = !states.is_selected(option);
            if is_other {
                control::choose(store, s.mem, option, true);
            }
            control::says_value(s.mem, r, given);
            s.set(AT, Value::int(at + 1));
            match is_other {
                true => s.run(web(store).choice_tells, [field, Value::TRUE], GOT, NEXT),
                false => s.to(NEXT),
            }
        }
        (READ, _) if text::len(store, s.mem, s.at(TEXT)) == 0 => goes_on(s),
        (READ, Some(Sort::Moment)) => s.to(BEFORE),
        (READ, _) => {
            let data = s.at(TEXT);
            let event = entered(s, "beforeinput", event::flag::CANCELABLE, data);
            s.run(dispatch, [event, field, Value::int(OUTSIDE)], GOT, BEFORE)
        }
        (BEFORE, Some(sort)) => {
            if sort == Sort::Text && s.at(GOT) == Value::FALSE {
                return goes_on(s);
            }
            let page = s.mem.get(r).owner();
            let before = control::value(store, s.mem, r);
            kept::note_before(s.mem, page, Some(before));
            let (data, length) = (s.at(TEXT), text::len(store, s.mem, s.at(TEXT)));
            control::set_value(s.mem, r, data);
            if sort == Sort::Text {
                s.set(LAST, field);
                frame_selection::choose(s.interpreter, s.mem, r, (length, length), false);
            }
            let event = match sort {
                Sort::Text => entered(s, "input", 0, data),
                _ => {
                    let flags = event::flag::BUBBLES | event::flag::COMPOSED;
                    fires(s, Home::Event, "input", flags, &[])
                }
            };
            s.run(dispatch, [event, field, Value::int(OUTSIDE)], GOT, WROTE)
        }
        (stage, _) => unreachable!("no stage of a field: {stage}"),
    }
}
