//! HTML §4.10.21 Constraints: which controls take part, what each suffers from, the texts that say so, and the events of
//! validation. The texts are those of Chrome 159 in English.
//!
//! Residual. Not covered: `tooLong` and `tooShort`. The next diff builds: whether the value is one that the person typed. Absence shows as: a
//! form that is sent with a name shorter than its `minlength`.

use crate::control::{number, of_number, stepped_near, to_number};
use crate::event;
use crate::focus;
use crate::given::{Given, GivenText};
use crate::member::{Built, does, steps, web};
use crate::platform;
use crate::state::States;
use renderer_dom::Changes;
use renderer_dom::node::{self, Node};
use renderer_heap::{List, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::Call;
use renderer_js::machine::{A, B, Next, OWN, Step};
use renderer_js::matching;
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::pattern;
use renderer_js::text;
use url::Url;

/// What a control may suffer from, a bit each.
pub mod flag {
    pub const VALUE_MISSING: u16 = 1;
    pub const TYPE_MISMATCH: u16 = 1 << 1;
    pub const PATTERN_MISMATCH: u16 = 1 << 2;
    pub const RANGE_UNDERFLOW: u16 = 1 << 3;
    pub const RANGE_OVERFLOW: u16 = 1 << 4;
    pub const STEP_MISMATCH: u16 = 1 << 5;
    pub const CUSTOM_ERROR: u16 = 1 << 6;
    pub const BAD_INPUT: u16 = 1 << 7;
}

/// §4.10.5.1.5 "valid email address", without the anchors, and that of one label of what follows the `@`.
pub const EMAIL: &str = "^[a-zA-Z0-9.!#$%&'*+\\/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$";

impl States<'_> {
    /// Whether it is a "candidate for constraint validation". Chrome 159 leaves an image button out.
    pub fn is_candidate(self, r: Ref<Node>) -> bool {
        const NEVER: [&str; 4] = ["hidden", "image", "reset", "button"];
        self.is_submittable(r)
            && !self.is_disabled(r)
            && !self.is_input(r, &NEVER)
            && !(self.is_one(r, &["button"]) && self.button_type(r) != "submit")
            && !self.is_locked(r)
            && !self.ancestors(r).any(|r| self.is_one(r, &["datalist"]))
    }

    /// Whether `readonly` holds the control.
    pub fn is_locked(self, r: Ref<Node>) -> bool {
        const FREE: [&str; 9] = [
            "hidden", "range", "color", "checkbox", "radio", "file", "submit", "reset", "button",
        ];
        let takes = self.is_one(r, &["textarea"])
            || self.is_one(r, &["input"])
                && !self.is_input(r, &FREE)
                && !self.is_input(r, &["image"]);
        takes && self.has(r, "readonly")
    }

    /// What the control suffers from, whether it is a candidate or not. Its elements are those of `is_listed`.
    pub fn problems(self, r: Ref<Node>) -> u16 {
        let mut all = 0;
        let mut put = |bit, is| all |= if is { bit } else { 0 };
        put(flag::CUSTOM_ERROR, self.custom(r).is_some());
        if !self.is_submittable(r) || self.is_disabled(r) || self.is_one(r, &["button"]) {
            return all;
        }
        put(flag::VALUE_MISSING, self.misses(r));
        if !self.is_one(r, &["input"]) {
            return all;
        }
        let (kind, value) = (self.input_type(r), self.input_value(r));
        let is_bad = self.is_half_written(r) || self.is_no_number(r);
        put(flag::BAD_INPUT, is_bad);
        if value.is_empty() {
            return all;
        }
        match &kind[..] {
            "email" => put(flag::TYPE_MISMATCH, self.wrong_email(r, &value).is_some()),
            "url" => put(flag::TYPE_MISMATCH, Url::parse(&value, None).is_none()),
            _ => {}
        }
        put(flag::PATTERN_MISMATCH, self.mismatches(r, &kind, &value));
        if let Some(number) = to_number(&kind, &value) {
            let [under, over] = self.is_beyond(r, &kind, number);
            put(flag::RANGE_UNDERFLOW, under);
            put(flag::RANGE_OVERFLOW, over);
            let near = stepped_near(self, r, number);
            put(
                flag::STEP_MISMATCH,
                near.is_some_and(|[below, above]| below != above),
            );
        }
        all
    }

    /// Whether the number lies below the minimum, and above the maximum. A range of times may go over midnight.
    pub fn is_beyond(self, r: Ref<Node>, kind: &str, number: f64) -> [bool; 2] {
        // A range has its value within its bounds.
        if kind == "range" {
            return [false; 2];
        }
        let [least, most] = self.bounds(r);
        if let (Some(least), Some(most)) = (least, most)
            && least > most
            && kind == "time"
        {
            return [number > most && number < least; 2];
        }
        [
            least.is_some_and(|least| number < least),
            most.is_some_and(|most| number > most),
        ]
    }

    /// Whether a time of it has seconds by its step.
    pub fn has_seconds(self, r: Ref<Node>) -> bool {
        self.step(r).is_some_and(|(step, _)| step % 60_000.0 != 0.0)
    }

    /// Whether it "suffers from being missing": §4.10.5.3.4, §4.10.7 and §4.10.11 The required attribute.
    fn misses(self, r: Ref<Node>) -> bool {
        const FREE: [&str; 7] = [
            "hidden", "range", "color", "submit", "image", "reset", "button",
        ];
        if self.is_input(r, &["radio"]) {
            // One without a name has no group, and Chrome 159 asks nothing of it.
            if self.text(r, "name").is_none_or(|name| name.is_empty()) {
                return false;
            }
            let group = self.group(r);
            let is_needed =
                self.has(r, "required") || group.iter().any(|r| self.has(*r, "required"));
            return is_needed && !self.is_checked(r) && !group.iter().any(|r| self.is_checked(*r));
        }
        if !self.has(r, "required") || self.is_locked(r) {
            return false;
        }
        if self.is_input(r, &["checkbox"]) {
            return !self.is_checked(r);
        }
        if self.is_input(r, &["file"]) {
            return self.files(r).is_empty();
        }
        if self.is_one(r, &["select"]) {
            let options = self.options(r);
            let selected = self.selected(r, &options);
            let is_first = |place: usize| place == 0 && self.is_placeholder(r, options[0]);
            return !selected
                .iter()
                .enumerate()
                .any(|(i, is)| *is && !is_first(i));
        }
        if self.is_one(r, &["textarea"]) {
            return self.area_value(r).is_empty();
        }
        !self.is_input(r, &FREE) && self.input_value(r).is_empty()
    }

    /// §4.10.7 "placeholder label option", given the first option.
    fn is_placeholder(self, select: Ref<Node>, option: Ref<Node>) -> bool {
        let size = self.text(select, "size").and_then(|size| number(&size));
        !self.has(select, "multiple")
            && size.unwrap_or(1.0) <= 1.0
            && self.option_value(option).is_empty()
            && self.parent(option) == Some(select)
    }

    /// §4.10.5.3.6 The pattern attribute of a control of this type, where it is a pattern.
    pub fn own_pattern(self, r: Ref<Node>, kind: &str) -> Option<String> {
        const KINDS: [&str; 6] = ["text", "search", "tel", "url", "email", "password"];
        if !self.is_one(r, &["input"]) || !KINDS.contains(&kind) {
            return None;
        }
        let given = self.text(r, "pattern")?;
        let made = self
            .store
            .pattern(pattern::ready(self.store, &given, "v"))
            .made();
        made.is_some_and(|made| made.program.is_ok())
            .then_some(given)
    }

    /// Whether the value is none that the pattern takes.
    ///
    /// Residual: the match runs in one go, whatever the page's pattern asks of it. The diff that gives the members of validation a
    /// machine for it lets it rest; until then a pattern that tries without end holds the page.
    fn mismatches(self, r: Ref<Node>, kind: &str, value: &str) -> bool {
        let Some(given) = self.own_pattern(r, kind) else {
            return false;
        };
        let id = pattern::ready(self.store, &format!("^(?:{given})$"), "v");
        let matches = |value: &str| matching::at_once(self.store, id, &value.into(), 0);
        match kind == "email" && self.has(r, "multiple") {
            true => !value.split(',').all(matches),
            false => !matches(value),
        }
    }

    /// Why the value is no address of a mailbox, or no list of such.
    fn wrong_email(self, r: Ref<Node>, value: &str) -> Option<String> {
        match self.has(r, "multiple") {
            true => value
                .split(',')
                .find_map(|one| self.wrong_address(one.trim_ascii())),
            false => self.wrong_address(value),
        }
    }

    fn wrong_address(self, address: &str) -> Option<String> {
        let id = pattern::ready(self.store, EMAIL, "");
        if matching::at_once(self.store, id, &address.into(), 0) {
            return None;
        }
        if address.is_empty() {
            return Some("Please enter a non-empty email address.".to_owned());
        }
        let Some((local, domain)) = address.split_once('@') else {
            return Some(format!(
                "Please include an '@' in the email address. '{address}' is missing an '@'."
            ));
        };
        let wrong = |part: &str, more: &str| {
            let is_wrong = |c: &char| !c.is_ascii_alphanumeric() && !more.contains(*c);
            part.chars().find(is_wrong)
        };
        Some(if local.is_empty() {
            format!("Please enter a part followed by '@'. '{address}' is incomplete.")
        } else if domain.is_empty() {
            format!("Please enter a part following '@'. '{address}' is incomplete.")
        } else if let Some(c) = wrong(local, ".!#$%&'*+/=?^_`{|}~-") {
            format!("A part followed by '@' should not contain the symbol '{c}'.")
        } else if let Some(c) = wrong(domain, ".-") {
            format!("A part following '@' should not contain the symbol '{c}'.")
        } else if domain.starts_with('.') || domain.ends_with('.') || domain.contains("..") {
            format!("'.' is used at a wrong position in '{domain}'.")
        } else {
            "Please enter an email address.".to_owned()
        })
    }

    /// The "custom validity error message", if there is one.
    fn custom(self, r: Ref<Node>) -> Option<Value> {
        let message = node::control(self.mem, r)?.message;
        (message != Value::HOLE).then_some(message)
    }

    pub fn is_valid(self, r: Ref<Node>) -> bool {
        !self.is_candidate(r) || self.problems(r) == 0
    }

    /// What `validationMessage` says of a candidate that has a problem.
    fn message(self, r: Ref<Node>) -> String {
        let has = |bit| self.problems(r) & bit != 0;
        if !self.is_candidate(r) || self.problems(r) == 0 {
            return String::new();
        }
        if let Some(message) = self.custom(r) {
            return text::whole(self.store, self.mem, message).to_string();
        }
        let (kind, value) = (self.input_type(r), self.input_value(r));
        let is_input = self.is_one(r, &["input"]);
        if has(flag::BAD_INPUT) && self.is_no_number(r) {
            return "Please enter a number.".to_owned();
        }
        if has(flag::BAD_INPUT) {
            const TEXT: &str =
                "Please enter a valid value. The field is incomplete or has an invalid date.";
            return TEXT.to_owned();
        }
        if has(flag::VALUE_MISSING) {
            let text = match &kind[..] {
                _ if self.is_one(r, &["select"]) => "Please select an item in the list.",
                "checkbox" if is_input => "Please check this box if you want to proceed.",
                "radio" if is_input => "Please select one of these options.",
                "file" if is_input => "Please select a file.",
                _ => "Please fill out this field.",
            };
            return text.to_owned();
        }
        if has(flag::TYPE_MISMATCH) {
            let wrong = self.wrong_email(r, &value).filter(|_| kind == "email");
            return wrong.unwrap_or_else(|| "Please enter a URL.".to_owned());
        }
        if has(flag::PATTERN_MISMATCH) {
            return "Please match the requested format.".to_owned();
        }
        let shown = |number: f64| shown(&kind, number, self.has_seconds(r));
        let is_moment = kind != "number";
        let [least, most] = self
            .bounds(r)
            .map(|bound| bound.map_or(String::new(), shown));
        if has(flag::RANGE_UNDERFLOW) && has(flag::RANGE_OVERFLOW) {
            return match &kind[..] {
                "time" => format!("Value must be between {least} and {most}."),
                _ => {
                    format!("Minimum value ({least}) must be less than the maximum value ({most}).")
                }
            };
        }
        if has(flag::RANGE_UNDERFLOW) {
            return match is_moment {
                true => format!("Value must be {least} or later."),
                false => format!("Value must be greater than or equal to {least}."),
            };
        }
        if has(flag::RANGE_OVERFLOW) {
            return match is_moment {
                true => format!("Value must be {most} or earlier."),
                false => format!("Value must be less than or equal to {most}."),
            };
        }
        let number = to_number(&kind, &value).expect("a value that misses a step is a number");
        let near = stepped_near(self, r, number).expect("what misses a step has steps");
        let [below, above] = near.map(shown);
        let most = self.bounds(r)[1];
        if most.is_some_and(|most| near[1] > most) {
            return format!("Please enter a valid value. The nearest valid value is {below}.");
        }
        format!("Please enter a valid value. The two nearest valid values are {below} and {above}.")
    }
}

/// A number of a control as its message writes it, and a suggestion for it: BaseTemporalInputType::LocalizeValue. `has_seconds`: a time says them where there
/// are none.
pub fn shown(kind: &str, number: f64, has_seconds: bool) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let written = of_number(kind, number);
    let day = |of: &str| {
        let mut parts = of.splitn(3, '-');
        let mut next = || parts.next().unwrap_or_default().to_owned();
        let (year, month, day) = (next(), next(), next());
        format!("{month}/{day}/{year}")
    };
    let time = |of: &str| {
        let (hour, rest) = of.split_once(':').unwrap_or((of, ""));
        let hour: u32 = hour.parse().unwrap_or(0);
        let half = if hour < 12 { "AM" } else { "PM" };
        let none = if has_seconds && rest.len() == 2 {
            ":00"
        } else {
            ""
        };
        // Between the two stands U+202F NARROW NO-BREAK SPACE.
        format!(
            "{}:{rest}{none}\u{202F}{half}",
            if hour.is_multiple_of(12) {
                12
            } else {
                hour % 12
            }
        )
    };
    match kind {
        "date" => day(&written),
        "time" => time(&written),
        "datetime-local" => match written.split_once('T') {
            Some((of_day, of_time)) => format!("{}, {}", day(of_day), time(of_time)),
            None => written,
        },
        "month" => match written.split_once('-') {
            Some((year, month)) => {
                let place = month.parse::<usize>().unwrap_or(1).clamp(1, 12);
                format!("{} {year}", MONTHS[place - 1])
            }
            None => written,
        },
        "week" => match written.split_once("-W") {
            Some((year, week)) => format!("Week {week}, {year}"),
            None => written,
        },
        _ => written,
    }
}

fn states<'a>(call: &'a Call<'_, '_>) -> States<'a> {
    States {
        store: call.interpreter.store,
        mem: call.mem,
    }
}

/// The members of every listed element.
pub const CONTROL: &[Built] = &[
    does("willValidate", |call| {
        Ok(Value::boolean(states(call).is_candidate(call.this_node())))
    }),
    does("validity", |call| {
        let this = call.this_node();
        let made = platform::same(call, "validity", Home::ValidityState)?;
        let r = made.as_object().expect("just made");
        platform::set(call.mem, r, Home::ValidityState, Value::object(this));
        Ok(made)
    }),
    does("validationMessage", |call| {
        let message = states(call).message(call.this_node());
        Ok(text::of_str(call.mem, &message))
    }),
    steps("checkValidity", 1, check),
    steps("reportValidity", 1, report),
    does("setCustomValidity", |call| {
        let this = call.this_node();
        let given = call.text_of(0).expect("a DOMString").to_string();
        let given = given.replace("\r\n", "\n").replace('\r', "\n");
        let message = match given.is_empty() {
            true => Value::HOLE,
            false => text::of_str(call.mem, &given),
        };
        node::control_mut(call.mem, this).message = message;
        Changes::note(call.mem, this);
        Ok(Value::UNDEFINED)
    }),
];

/// Those of a form.
pub const FORM: &[Built] = &[
    steps("checkValidity", 1, check),
    steps("reportValidity", 1, report),
];

fn check(s: &mut Step<'_, '_>) -> Next {
    let this = s.at(B);
    s.run_last(web(s.interpreter.store).validate, [this, Value::FALSE])
}

/// "Report validity steps".
fn report(s: &mut Step<'_, '_>) -> Next {
    let this = s.at(B);
    s.run_last(web(s.interpreter.store).validate, [this, Value::TRUE])
}

/// "Check validity" of the control in `A`, or "statically validate the constraints" of the form there: `invalid` at each control
/// that has a problem, and "interactively validate" with a true `B`: the first that no listener dealt with gets the focus, as in Chrome
/// 159, if it can have it, and who shows the page may say there what is wrong. Whether none has a problem.
pub fn validate(s: &mut Step<'_, '_>) -> Next {
    const WRONG: usize = OWN;
    const GOT: usize = OWN + 1;
    const PLACE: usize = OWN + 2;
    /// The stages behind those of the events, of which there is one for each control.
    const SHOWS: i32 = -1;
    const SHOWN: i32 = -2;
    let r = s.object(A);
    if s.stage() == 0 {
        let states = States {
            store: s.interpreter.store,
            mem: s.mem,
        };
        let all = match states.is_one(r, &["form"]) {
            true => states.controls(r, States::is_submittable),
            false => vec![r],
        };
        let count = all.len();
        let wrong = all.into_iter().filter(|r| !states.is_valid(*r));
        let wrong: Vec<Value> = wrong.map(Value::object).collect();
        s.work.charge(count as u64);
        let wrong = List::default().extend(s.mem, wrong);
        let wrong = Row::value(Row::of(s.mem, wrong));
        s.set(WRONG, wrong);
    }
    let wrong = *s.mem.get(s.row(WRONG)).cells;
    if s.stage() == SHOWS {
        while let Some(next) = wrong.get(s.mem, s.number(PLACE) as u32) {
            if next != Value::NULL && need!(focus::is_focusable(s, node::of_value(next))) {
                let given = [next, Value::int(focus::SCROLLS)];
                return s.run(web(s.interpreter.store).refocus, given, GOT, SHOWN);
            }
            s.set_number(PLACE, s.number(PLACE) + 1.0);
        }
        return s.to(SHOWN);
    }
    if s.stage() == SHOWN {
        return s.return_boolean(wrong.is_empty());
    }
    let place = s.stage() as u32;
    if place > 0 && s.at(GOT) == Value::FALSE {
        wrong.set(s.mem, place - 1, Value::NULL);
    }
    let Some(next) = wrong.get(s.mem, place) else {
        s.set_number(PLACE, 0.0);
        return s.to(if s.at(B) == Value::TRUE { SHOWS } else { SHOWN });
    };
    let (home, flags) = (Home::Event, event::flag::CANCELABLE);
    let event = event::create(s.interpreter, s.mem, home, "invalid", flags, &[]);
    let given = [Value::object(event), next, Value::int(0)];
    s.run(
        web(s.interpreter.store).dispatch,
        given,
        GOT,
        place as i32 + 1,
    )
}

/// The control whose ValidityState it is.
fn of(call: &Call<'_, '_>) -> Ref<Node> {
    let state = platform::state(call.mem, call.this_node()).as_object();
    state.expect("a ValidityState is of a control")
}

macro_rules! says {
    ($name:literal, $bit:expr) => {
        does($name, |call| {
            Ok(Value::boolean(states(call).problems(of(call)) & $bit != 0))
        })
    };
}

/// ValidityState, which says how its control is now.
pub const STATE: &[Built] = &[
    says!("valueMissing", flag::VALUE_MISSING),
    says!("typeMismatch", flag::TYPE_MISMATCH),
    says!("patternMismatch", flag::PATTERN_MISMATCH),
    says!("rangeUnderflow", flag::RANGE_UNDERFLOW),
    says!("rangeOverflow", flag::RANGE_OVERFLOW),
    says!("stepMismatch", flag::STEP_MISMATCH),
    says!("customError", flag::CUSTOM_ERROR),
    does("tooLong", |_| Ok(Value::FALSE)),
    does("tooShort", |_| Ok(Value::FALSE)),
    says!("badInput", flag::BAD_INPUT),
    does("valid", |call| {
        Ok(Value::boolean(states(call).problems(of(call)) == 0))
    }),
];
