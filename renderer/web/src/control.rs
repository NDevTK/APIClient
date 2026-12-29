//! HTML §4.10 Forms: the value and the checkedness of a control, and which options of a select are selected. What a script or a
//! person's act said lies in the element's `Control`; the rest is what the attributes say, read when it is asked for.
//!
//! Residual: `files` and the file system behind it, the `list` of suggestions as a picker shows it, and what focus and typing do.
//! They come with File and with input from a person; until then a file input has no files.

use crate::blob;
use crate::element;
use crate::moment;
use crate::number_input;
use crate::state::States;
use renderer_content::store::Name;
use renderer_css::resolver;
use renderer_dom::control::{Control, flag};
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{Kind, QName, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::object::ObjectValue;
use renderer_js::store::Store;
use renderer_js::text;

/// HTML §4.10.5: the ways in which `value` is what it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Value,
    Default,
    DefaultOn,
    Filename,
}

pub fn mode(kind: &str) -> Mode {
    match kind {
        "hidden" | "submit" | "image" | "reset" | "button" => Mode::Default,
        "checkbox" | "radio" => Mode::DefaultOn,
        "file" => Mode::Filename,
        _ => Mode::Value,
    }
}

/// HTML §2.3.4.3 "valid floating-point number", as the number it is.
pub fn number(text: &str) -> Option<f64> {
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    let mut rest = text.strip_prefix('-').unwrap_or(text);
    let whole = digits(rest);
    rest = &rest[whole..];
    if let Some(behind) = rest.strip_prefix('.') {
        let count = digits(behind);
        if count == 0 {
            return None;
        }
        rest = &behind[count..];
    } else if whole == 0 {
        return None;
    }
    if let Some(behind) = rest.strip_prefix(['e', 'E']) {
        let behind = behind.strip_prefix(['+', '-']).unwrap_or(behind);
        let count = digits(behind);
        if count == 0 {
            return None;
        }
        rest = &behind[count..];
    }
    let number = rest.is_empty().then(|| text.parse::<f64>().ok())??;
    number.is_finite().then_some(number)
}

/// The best representation of a number as a floating-point number, as ECMAScript writes one.
pub fn written(number: f64) -> String {
    renderer_js::number::text(number)
}

/// What a type of an input says of steps: HTML §4.10.5.3.8 The step attribute, "step scale factor", "default step" and "default step
/// base".
struct Steps {
    scale: f64,
    default: f64,
    base: f64,
}

fn steps(kind: &str) -> Option<Steps> {
    let (scale, default, base) = match kind {
        "number" | "range" | "month" => (1.0, 1.0, 0.0),
        "date" => (86_400_000.0, 1.0, 0.0),
        "week" => (604_800_000.0, 1.0, -259_200_000.0),
        "time" | "datetime-local" => (1000.0, 60.0, 0.0),
        _ => return None,
    };
    Some(Steps {
        scale,
        default,
        base,
    })
}

/// "The algorithm to convert a string to a number" of a type.
pub fn to_number(kind: &str, text: &str) -> Option<f64> {
    match kind {
        "number" | "range" => number(text),
        _ => moment::read(kind, text),
    }
}

/// "The algorithm to convert a number to a string", or an empty text for what the type cannot say.
pub fn of_number(kind: &str, number: f64) -> String {
    match kind {
        "number" | "range" => written(number),
        _ => moment::write(kind, number),
    }
}

impl States<'_> {
    pub fn control(self, r: Ref<Node>) -> Option<&'static str> {
        const KINDS: [&str; 8] = [
            "input", "textarea", "select", "button", "output", "fieldset", "object", "option",
        ];
        KINDS.into_iter().find(|kind| self.is_one(r, &[*kind]))
    }

    pub fn held(&self, r: Ref<Node>) -> Option<&Control> {
        node::control(self.mem, r)
    }

    pub fn text(self, r: Ref<Node>, name: &str) -> Option<String> {
        let value = self.value(r, name)?;
        Some(text::whole(self.store, self.mem, value).to_string())
    }

    /// "Checkedness". Of the radio buttons of a group that the parser made the last checked one is.
    pub fn is_checked(self, r: Ref<Node>) -> bool {
        if let Some(held) = self.held(r).filter(|held| held.has(flag::HELD)) {
            return held.has(flag::ON);
        }
        let says = |r: Ref<Node>| self.has(r, "checked");
        if !says(r) || self.input_type(r) != "radio" {
            return says(r);
        }
        let mut is_behind = false;
        let is_later = |other: Ref<Node>| {
            let is_open = self.held(other).is_none_or(|held| !held.has(flag::HELD));
            let was_behind = is_behind;
            is_behind |= other == r;
            was_behind && is_open && says(other)
        };
        !self.group(r).into_iter().any(is_later)
    }

    /// HTML §4.10.5.1.16 "radio button group", in tree order with the button itself.
    pub fn group(self, r: Ref<Node>) -> Vec<Ref<Node>> {
        let name = self.text(r, "name").filter(|name| !name.is_empty());
        let Some(name) = name else {
            return vec![r];
        };
        let form = self.form(r);
        let all = self.tree(self.root(r));
        let all = all.filter(|other| self.mem.get(*other).is_a(Kind::Element));
        all.filter(|other| {
            self.is_input(*other, &["radio"])
                && self.text(*other, "name").as_ref() == Some(&name)
                && self.form(*other) == form
        })
        .collect()
    }

    /// The value of a control that is the text of an attribute or of a script, with the text that sanitizing makes of it if that is
    /// another: HTML §4.10.5 and §4.10.11.
    fn raw(self, r: Ref<Node>) -> Option<Value> {
        let held = self.held(r).map(|held| held.value);
        held.filter(|v| *v != Value::HOLE)
            .or_else(|| self.value(r, "value"))
    }

    /// "Value sanitization algorithm" of the input, given the text: another one, or none where it stays.
    pub fn sanitized(self, r: Ref<Node>, given: &str) -> Option<String> {
        let kind = self.input_type(r);
        let plain = |text: &str| text.replace(['\n', '\r'], "");
        let is_space = |c| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ');
        let made = match &kind[..] {
            "text" | "search" | "tel" | "password" => plain(given),
            "url" => plain(given).trim_matches(is_space).to_owned(),
            "email" if self.has(r, "multiple") => {
                let given = plain(given);
                let parts: Vec<&str> = given
                    .split(',')
                    .map(|part| part.trim_matches(is_space))
                    .collect();
                parts.join(",")
            }
            "email" => plain(given).trim_matches(is_space).to_owned(),
            "number" => given.to_owned().filter_by(|text| number(text).is_some()),
            "range" => self.ranged(r, number(given)),
            "color" => {
                let [red, green, blue, _] = renderer_css::color::known(given).unwrap_or([0; 4]);
                format!("#{red:02x}{green:02x}{blue:02x}")
            }
            "datetime-local" => moment::normalized(given).unwrap_or_default(),
            "date" | "month" | "week" | "time" => given
                .to_owned()
                .filter_by(|text| moment::read(&kind, text).is_some()),
            _ => return None,
        };
        (made != given).then_some(made)
    }

    /// Whether neither an attribute nor a script nor the person ever gave it a value.
    pub fn has_no_value(self, r: Ref<Node>) -> bool {
        self.raw(r).is_none()
    }

    /// HTML §4.10.5.3.9 The list attribute: the "suggestions source element" of an input.
    pub fn suggestions(self, r: Ref<Node>) -> Option<Ref<Node>> {
        const NONE: [&str; 9] = [
            "hidden", "password", "checkbox", "radio", "file", "submit", "image", "reset", "button",
        ];
        let id = self.text(r, "list")?;
        if NONE.contains(&&self.input_type(r)[..]) {
            return None;
        }
        let mut all = self.tree(self.root(r));
        let found = all.find(|r| {
            self.mem.get(*r).is_a(Kind::Element) && self.text(*r, "id").as_ref() == Some(&id)
        });
        found.filter(|r| self.is_one(*r, &["datalist"]))
    }

    /// What `value` reads of an input as a text.
    pub fn input_value(self, r: Ref<Node>) -> String {
        let kind = self.input_type(r);
        let given = match mode(&kind) {
            Mode::Filename => return String::new(),
            Mode::Default => return self.text(r, "value").unwrap_or_default(),
            Mode::DefaultOn => return self.text(r, "value").unwrap_or("on".to_owned()),
            Mode::Value => self.raw(r),
        };
        let given = given.map(|v| text::whole(self.store, self.mem, v).to_string());
        let mut given = given.unwrap_or_default();
        // What a script gives is another text before it is kept, so this is as the person wrote it. Chrome 159 reads what the field shows.
        let is_written = self.held(r).is_some_and(|held| held.value != Value::HOLE);
        if is_written {
            match &kind[..] {
                "url" => return given,
                "number" => given = number_input::said(&given).to_owned(),
                _ => {}
            }
        }
        self.sanitized(r, &given).unwrap_or(given)
    }

    /// What a field of one line shows, which is more than its value where the person wrote what is no number yet, or a space.
    fn shown_in_line(self, r: Ref<Node>) -> String {
        let value = self.input_value(r);
        let is_number = match &self.input_type(r)[..] {
            "number" => true,
            "email" => false,
            // What another one keeps may be no text: a file control's are its files.
            _ => return value,
        };
        let raw = self.held(r).map(|held| held.value);
        let raw = raw.filter(|raw| *raw != Value::HOLE);
        let raw = raw.map(|raw| text::whole(self.store, self.mem, raw).to_string());
        let is_own = |raw: &String| is_number || raw.trim() == value;
        raw.filter(is_own).unwrap_or(value)
    }

    /// HTML §4.10.21.3 "suffering from bad input" of a number: something stands in it that is none.
    pub fn is_no_number(self, r: Ref<Node>) -> bool {
        self.is_input(r, &["number"])
            && self.input_value(r).is_empty()
            && !self.shown_in_line(r).is_empty()
    }

    fn numeral(self, r: Ref<Node>, name: &str) -> Option<f64> {
        to_number(&self.input_type(r), &self.text(r, name)?)
    }

    /// "Minimum" and "maximum".
    pub fn bounds(self, r: Ref<Node>) -> [Option<f64>; 2] {
        let [least, most] = ["min", "max"].map(|name| self.numeral(r, name));
        if self.input_type(r) == "range" {
            return [least.or(Some(0.0)), most.or(Some(100.0))];
        }
        [least, most]
    }

    /// Of a range how far its value is from the least one to the greatest, of 1.
    pub fn share(self, r: Ref<Node>) -> f64 {
        let [least, most] = self.bounds(r).map(|bound| bound.expect("a range has both"));
        let value = to_number("range", &self.input_value(r)).unwrap_or(least);
        if most > least {
            (value - least) / (most - least)
        } else {
            0.0
        }
    }

    /// "Allowed value step", and the "step base".
    pub fn step(self, r: Ref<Node>) -> Option<(f64, f64)> {
        let of = steps(&self.input_type(r))?;
        let given = self.text(r, "step").unwrap_or_default();
        if given.eq_ignore_ascii_case("any") {
            return None;
        }
        let step = number(&given)
            .filter(|step| *step > 0.0)
            .unwrap_or(of.default);
        let base = self.numeral(r, "min").or_else(|| self.numeral(r, "value"));
        Some((step * of.scale, base.unwrap_or(of.base)))
    }

    /// HTML §4.10.5.1.13 Range state: the nearest number that the control can have.
    fn ranged(self, r: Ref<Node>, given: Option<f64>) -> String {
        let [least, most] = self.bounds(r).map(|bound| bound.expect("a range has both"));
        let middle = if most < least {
            least
        } else {
            least + (most - least) / 2.0
        };
        let mut value = given.unwrap_or(middle).min(most).max(least);
        if let Some((step, base)) = self.step(r) {
            value = settled(base + ((value - base) / step).round() * step, step, base);
            if value > most.max(least) {
                value = settled(value - step, step, base);
            }
            if value < least {
                value = settled(value + step, step, base);
            }
        }
        written(value)
    }

    /// HTML §4.10.11 "child text content" with the line breaks of the API value.
    pub fn area_value(self, r: Ref<Node>) -> String {
        let held = self.held(r).map(|held| held.value);
        let given = match held.filter(|v| *v != Value::HOLE) {
            Some(value) => text::whole(self.store, self.mem, value).to_string(),
            None => self.child_text(r),
        };
        given.replace("\r\n", "\n").replace('\r', "\n")
    }

    /// The units of what stands in a field that the person types into.
    pub fn written_in(self, r: Ref<Node>) -> Vec<u16> {
        let whole = match self.is_one(r, &["textarea"]) {
            true => self.area_value(r),
            false => self.shown_in_line(r),
        };
        whole.encode_utf16().collect()
    }

    /// Where the selection is in a field of so many units: at the end of a value that a script gave, and at the start of any other, until
    /// one is made.
    pub fn chosen(self, r: Ref<Node>, length: u32) -> (u32, u32) {
        match self.held(r) {
            Some(held) if held.has(flag::PLACED) => (held.start.min(length), held.end.min(length)),
            Some(held) if held.value != Value::HOLE => (length, length),
            _ => (0, 0),
        }
    }

    pub fn child_text(self, r: Ref<Node>) -> String {
        let mut out = String::new();
        for child in node::children(self.mem, r) {
            if self.mem.get(child).is_a(Kind::Text) {
                let data = text::whole(self.store, self.mem, self.mem.get(child).data());
                out.push_str(&data.to_string());
            }
        }
        out
    }

    /// HTML §4.10.7 "list of options".
    pub fn options(self, select: Ref<Node>) -> Vec<Ref<Node>> {
        let all = self.tree(select);
        all.filter(|r| self.select_of(*r) == Some(select)).collect()
    }

    /// The select whose list has the option.
    pub fn select_of(self, r: Ref<Node>) -> Option<Ref<Node>> {
        if !self.mem.get(r).is_a(Kind::Element) || !self.is_one(r, &["option"]) {
            return None;
        }
        let stops = |r: &Ref<Node>| self.is_one(*r, &["select", "datalist", "option", "hr"]);
        let above = self.ancestors(r).find(stops);
        above.filter(|above| self.is_one(*above, &["select"]))
    }

    /// "Display size" 1 and one choice: a box that has always one option selected, where there is one.
    fn drops_down(self, select: Ref<Node>) -> bool {
        !self.has(select, "multiple") && self.is_menu(select)
    }

    /// HTML §15.5.16 The select element: whether it is a drop-down box, and not a list box.
    pub fn has_open_picker(self, select: Ref<Node>) -> bool {
        let held = node::control(self.mem, select);
        held.is_some_and(|held| held.has(flag::OPEN))
    }

    /// The place of the option that the select shows while a person goes over them by the keys: see `Control::start`.
    pub fn looked_at(self, select: Ref<Node>) -> Option<usize> {
        let held = node::control(self.mem, select)?;
        (held.start as usize).checked_sub(1)
    }

    pub fn is_menu(self, select: Ref<Node>) -> bool {
        resolver::rows(self.store, self.mem, select).is_none()
    }

    /// What the option itself says of its "selectedness".
    fn says_selected(self, r: Ref<Node>) -> bool {
        match self.held(r).filter(|held| held.has(flag::HELD)) {
            Some(held) => held.has(flag::ON),
            None => self.has(r, "selected"),
        }
    }

    /// Which of these options, the list of a select, are selected: "selectedness setting algorithm".
    pub fn selected(self, select: Ref<Node>, options: &[Ref<Node>]) -> Vec<bool> {
        let mut all: Vec<bool> = options.iter().map(|r| self.says_selected(*r)).collect();
        if self.has(select, "multiple") {
            return all;
        }
        let mut last = all.iter().rposition(|is| *is);
        let is_none = self
            .held(select)
            .is_some_and(|held| held.has(flag::NONE) && held.count == options.len() as u32);
        if last.is_none() && self.drops_down(select) && !is_none {
            last = options.iter().position(|r| !self.is_disabled(*r));
        }
        for (i, is) in all.iter_mut().enumerate() {
            *is = Some(i) == last;
        }
        all
    }

    pub fn is_selected(self, r: Ref<Node>) -> bool {
        let Some(select) = self.select_of(r) else {
            return self.says_selected(r);
        };
        let is_one = self.says_selected(r);
        if self.has(select, "multiple") {
            return is_one;
        }
        // One that does not say so is it as the first alone, which the option before it mostly answers.
        let before = |r: &Ref<Node>| self.mem.get(*r).previous().some();
        let mut before = std::iter::successors(before(&r), before);
        let may_be = |r: Ref<Node>| self.select_of(r) == Some(select) && !self.is_disabled(r);
        if !is_one && before.any(may_be) {
            return false;
        }
        let options = self.options(select);
        let place = options.iter().position(|option| *option == r);
        self.selected(select, &options)[place.expect("one of its select's options")]
    }

    /// HTML §4.10.10 "text" of an option.
    pub fn option_text(self, r: Ref<Node>) -> String {
        let mut out = String::new();
        let mut at = r;
        while let Some((next, _)) = node::after(self.mem, r, at) {
            at = next;
            let node = self.mem.get(at);
            let is_script = |r: &Ref<Node>| self.mem.get(*r).name().local() == Name::SCRIPT;
            if node.is_a(Kind::Text)
                && !self
                    .ancestors(at)
                    .take_while(|up| *up != r)
                    .any(|r| is_script(&r))
            {
                let data = text::whole(self.store, self.mem, node.data());
                out.push_str(&data.to_string());
            }
        }
        let is_space = |c| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ');
        let words = out.split(is_space).filter(|word| !word.is_empty());
        words.collect::<Vec<_>>().join(" ")
    }

    /// Its "label".
    pub fn option_label(self, r: Ref<Node>) -> String {
        let label = self.text(r, "label").filter(|label| !label.is_empty());
        label.unwrap_or_else(|| self.option_text(r))
    }

    pub fn option_value(self, r: Ref<Node>) -> String {
        self.text(r, "value").unwrap_or_else(|| self.option_text(r))
    }

    /// HTML §4.10.4 "labeled control" of a label.
    pub fn labeled(self, label: Ref<Node>) -> Option<Ref<Node>> {
        if let Some(id) = self.value(label, "for") {
            let id = text::whole(self.store, self.mem, id);
            let found = self.by_id(self.root(label), &id);
            return found.filter(|r| self.is_labelable(*r));
        }
        let mut inside = self.tree(label).skip(1);
        inside.find(|r| self.is_labelable(*r))
    }

    /// §4.10.5.1.17 File Upload state, the "selected files" of a control of files.
    pub fn files(self, r: Ref<Node>) -> Vec<Value> {
        let list = self.held(r).and_then(|held| held.value.as_object());
        let Some(list) = list.filter(|_| self.is_input(r, &["file"])) else {
            return Vec::new();
        };
        let count = blob::count(self.mem, list);
        (0..count)
            .filter_map(|i| blob::file(self.mem, list, i))
            .collect()
    }

    pub fn is_labelable(self, r: Ref<Node>) -> bool {
        const NAMES: [&str; 6] = [
            "button", "meter", "output", "progress", "select", "textarea",
        ];
        self.mem.get(r).is_a(Kind::Element)
            && (self.is_one(r, &NAMES)
                || self.is_one(r, &["input"]) && self.input_type(r) != "hidden")
    }

    /// HTML §4.10.2 "listed elements" and "submittable elements".
    pub fn is_listed(self, r: Ref<Node>) -> bool {
        const NAMES: [&str; 7] = [
            "button", "fieldset", "input", "object", "output", "select", "textarea",
        ];
        self.mem.get(r).is_a(Kind::Element) && self.is_one(r, &NAMES)
    }

    pub fn is_submittable(self, r: Ref<Node>) -> bool {
        self.mem.get(r).is_a(Kind::Element)
            && self.is_one(r, &["button", "input", "select", "textarea"])
    }

    /// Whether the control submits its form: HTML §4.10.2 "submit button".
    pub fn submits(self, r: Ref<Node>) -> bool {
        self.is_input(r, &["submit", "image"])
            || self.is_one(r, &["button"]) && self.button_type(r) == "submit"
    }

    /// HTML §4.10.6 The button element, the state of its `type`.
    pub fn button_type(self, r: Ref<Node>) -> &'static str {
        let is_plain = || {
            let parent = self.parent(r);
            self.has(r, "command")
                || self.has(r, "commandfor")
                || parent.is_some_and(|parent| self.is_one(parent, &["select"]))
        };
        match &self.keyword(r, "type")[..] {
            "reset" => "reset",
            "button" => "button",
            "submit" => "submit",
            _ if is_plain() => "button",
            _ => "submit",
        }
    }

    /// The controls of a form that are listed, or those that are submitted, in tree order.
    pub fn controls(self, form: Ref<Node>, is_one: fn(Self, Ref<Node>) -> bool) -> Vec<Ref<Node>> {
        let all = self.tree(self.root(form));
        all.filter(|r| is_one(self, *r) && self.form(*r) == Some(form))
            .collect()
    }
}

/// Rounds away what adding steps of a fraction leaves behind the last place that the step or its base has.
fn settled(value: f64, step: f64, base: f64) -> f64 {
    let [step, base] = [step, base].map(written);
    if step.contains('e') || base.contains('e') {
        return value;
    }
    let places = |of: &str| of.split('.').nth(1).map_or(0, str::len);
    let places = places(&step).max(places(&base)).min(15);
    format!("{value:.places$}")
        .parse()
        .expect("a number was written")
}

trait FilterBy {
    fn filter_by(self, is: impl Fn(&str) -> bool) -> String;
}

impl FilterBy for String {
    fn filter_by(self, is: impl Fn(&str) -> bool) -> String {
        if is(&self) { self } else { String::new() }
    }
}

/// The value of a control as its member `value` reads it. What came from an unknown stays known as such where nothing is changed.
pub fn value(store: &Store, mem: &mut Mem, r: Ref<Node>) -> Value {
    let states = States { store, mem };
    let whole = match states.control(r) {
        Some("input") => {
            let raw = match mode(&states.input_type(r)) {
                Mode::Value => states.raw(r),
                Mode::Default | Mode::DefaultOn => states.value(r, "value"),
                Mode::Filename => match states.files(r).first() {
                    Some(file) => {
                        let name = blob::of(store, mem, *file).expect("a File");
                        let name = text::whole(store, mem, mem.get(name).name);
                        return text::of_str(mem, &format!("C:\\fakepath\\{name}"));
                    }
                    None => None,
                },
            };
            let whole = states.input_value(r);
            let is_same = |raw: &Value| text::whole(store, mem, *raw).to_string() == whole;
            match raw.filter(is_same) {
                Some(raw) => return raw,
                None => whole,
            }
        }
        Some("textarea") => {
            let held = states.held(r).map(|held| held.value);
            let whole = states.area_value(r);
            let is_same = |raw: &Value| {
                *raw != Value::HOLE && text::whole(store, mem, *raw).to_string() == whole
            };
            match held.filter(is_same) {
                Some(raw) => return raw,
                None => whole,
            }
        }
        Some("select") => {
            let options = states.options(r);
            let place = states.selected(r, &options).iter().position(|is| *is);
            let whole = place.map_or(String::new(), |place| states.option_value(options[place]));
            let held = states.held(r).map(|held| held.value);
            let is_same = |held: &Value| {
                *held != Value::HOLE && text::whole(store, mem, *held).to_string() == whole
            };
            match held.filter(is_same) {
                Some(held) => return held,
                None => whole,
            }
        }
        Some("option") => match states.value(r, "value") {
            Some(value) => return value,
            None => states.option_text(r),
        },
        _ => states.text(r, "value").unwrap_or_default(),
    };
    text::of_str(mem, &whole)
}

/// HTML §4.10.22.2 "field that blocks implicit submission".
pub fn blocks_submission(states: States<'_>, r: Ref<Node>) -> bool {
    const TYPES: [&str; 12] = [
        "text",
        "search",
        "tel",
        "url",
        "email",
        "password",
        "date",
        "month",
        "week",
        "time",
        "datetime-local",
        "number",
    ];
    states.is_input(r, &TYPES)
}

/// Has the selection of a field be there, or nowhere until something makes one.
pub fn place(mem: &mut Mem, r: Ref<Node>, at: Option<(u32, u32)>) {
    let held = node::control_mut(mem, r);
    held.set(flag::PLACED, at.is_some());
    held.set(flag::FORWARD | flag::BACKWARD, false);
    (held.start, held.end) = at.unwrap_or((0, 0));
}

/// The value says what stands in the fields of a date from now on, and not the person.
fn fields_go_by_value(mem: &mut Mem, r: Ref<Node>) {
    if let Some(edit) = node::control(mem, r).and_then(|held| held.edit.some()) {
        let of = mem.edit(edit);
        (of.is_own, of.typed) = (0, Value::HOLE);
    }
}

/// Sets the value as a script does, which makes it dirty.
pub fn set_value(mem: &mut Mem, r: Ref<Node>, value: Value) {
    fields_go_by_value(mem, r);
    writes_value(mem, r, value);
}

/// Has a select say its value with this text, which is that of the option it has: a text that a source gave is known as such.
pub fn says_value(mem: &mut Mem, select: Ref<Node>, value: Value) {
    node::control_mut(mem, select).value = value;
}

/// The same for the value that the fields of a date make.
pub fn writes_value(mem: &mut Mem, r: Ref<Node>, value: Value) {
    let held = node::control_mut(mem, r);
    held.value = value;
    held.set(flag::CLEANED, false);
    Changes::note(mem, r);
}

/// Sets the checkedness, and in a group takes it from the others.
pub fn check(store: &Store, mem: &mut Mem, r: Ref<Node>, to: bool, is_dirty: bool) {
    let states = States { store, mem };
    let others = if to && states.is_input(r, &["radio"]) {
        states.group(r)
    } else {
        Vec::new()
    };
    for other in others {
        let states = States { store, mem };
        if other != r && states.is_checked(other) {
            let held = node::control_mut(mem, other);
            held.set(flag::ON, false);
            held.set(flag::HELD | flag::DIRTY, true);
            Changes::note(mem, other);
        }
    }
    let held = node::control_mut(mem, r);
    held.set(flag::ON, to);
    held.set(flag::HELD, true);
    held.set(flag::DIRTY, is_dirty || held.has(flag::DIRTY));
    Changes::note(mem, r);
}

/// Selects these options of a select and no other: a script's choice.
pub fn select(store: &Store, mem: &mut Mem, select: Ref<Node>, chosen: &[Ref<Node>]) {
    let options = States { store, mem }.options(select);
    let count = options.len() as u32;
    for option in options {
        hold(mem, option, chosen.contains(&option), true);
    }
    let held = node::control_mut(mem, select);
    held.count = count;
    held.set(flag::NONE, chosen.is_empty());
    Changes::note(mem, select);
}

/// Has an option be selected or not, whatever the others of its select are.
pub fn hold(mem: &mut Mem, option: Ref<Node>, is: bool, is_dirty: bool) {
    let held = node::control_mut(mem, option);
    held.set(flag::ON, is);
    held.set(flag::HELD, true);
    held.set(flag::DIRTY, is_dirty || held.has(flag::DIRTY));
    Changes::note(mem, option);
}

/// The setter of an option's `selected`.
pub fn choose(store: &Store, mem: &mut Mem, option: Ref<Node>, to: bool) {
    let states = States { store, mem };
    let of = states.select_of(option);
    if let Some(of) = of.filter(|of| !states.has(*of, "multiple")) {
        let chosen: &[Ref<Node>] = if to { &[option] } else { &[] };
        if to || states.is_selected(option) {
            select(store, mem, of, chosen);
            // "Ask for a reset": a box that drops down takes its first option again.
            node::control_mut(mem, of).set(flag::NONE, false);
        }
        return;
    }
    hold(mem, option, to, true);
}

/// What the attribute change steps of an input, an option and a select need of what was before.
pub struct Before {
    kind: String,
    value: String,
    index: Option<Ref<Node>>,
}

/// Whether the attribute of the element is one whose change these steps hear of, and what was there before it.
pub fn before(store: &Store, mem: &Mem, r: Ref<Node>, name: QName) -> Option<Before> {
    let states = States { store, mem };
    let said = store.text(name.local_name(store)).to_string();
    let kind = states.control(r)?;
    let hears = match kind {
        "input" => matches!(
            &said[..],
            "type" | "checked" | "name" | "form" | "min" | "max" | "step" | "value"
        ),
        "option" => said == "selected",
        "select" => matches!(&said[..], "multiple" | "size"),
        _ => false,
    };
    if !hears || name != QName::plain(name.local_name(store)) {
        return None;
    }
    let is_input = kind == "input";
    let options = if kind == "select" {
        states.options(r)
    } else {
        Vec::new()
    };
    let selected = states.selected(r, &options).iter().position(|is| *is);
    Some(Before {
        kind: if is_input {
            states.input_type(r)
        } else {
            String::new()
        },
        value: if is_input {
            states.input_value(r)
        } else {
            String::new()
        },
        index: selected.map(|place| options[place]),
    })
}

/// HTML §4.10.5 "attribute change steps" of an input, and those of an option and of a select.
pub fn changed(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Node>,
    name: QName,
    before: Before,
) {
    let store: &Store = interpreter.store;
    let said = store.text(name.local_name(store)).to_string();
    let states = States { store, mem };
    let has = states.has(r, &said);
    let is_dirty = states.held(r).is_some_and(|held| held.has(flag::DIRTY));
    match &said[..] {
        "checked" if !is_dirty => check(store, mem, r, has, false),
        "selected" if !is_dirty => {
            if has {
                choose(store, mem, r, true);
            } else {
                hold(mem, r, false, false);
            }
            node::control_mut(mem, r).set(flag::DIRTY, false);
        }
        "name" | "form" if states.is_input(r, &["radio"]) && states.is_checked(r) => {
            check(store, mem, r, true, false);
        }
        // The one that was the first stays the only one, where there may be one alone.
        "multiple" | "size" if !states.has(r, "multiple") => {
            if let Some(chosen) = before.index {
                select(store, mem, r, &[chosen]);
            }
        }
        "type" => {
            let now = states.input_type(r);
            fields_go_by_value(mem, r);
            let states = States { store, mem };
            let (old, new) = (mode(&before.kind), mode(&now));
            if old == Mode::Filename && new != Mode::Filename && states.held(r).is_some() {
                node::control_mut(mem, r).value = Value::HOLE;
            }
            if old == Mode::Value && new != Mode::Value {
                node::control_mut(mem, r).value = Value::HOLE;
                if !before.value.is_empty() && new != Mode::Filename {
                    let value = text::of_str(mem, &before.value);
                    let name = QName::plain(store.name("value"));
                    element::change_of(interpreter, mem, r, name, Some(value));
                }
            }
            // Only what the person writes from now on may be no value of its type.
            let states = States { store, mem };
            if new == Mode::Value
                && let Some(clean) = states.sanitized(r, &before.value)
                && states.held(r).is_some_and(|held| held.value != Value::HOLE)
            {
                let clean = text::of_str(mem, &clean);
                node::control_mut(mem, r).value = clean;
            }
            let states = States { store, mem };
            if now == "radio" && states.is_checked(r) {
                check(store, mem, r, true, false);
            }
            clean(store, mem, r, &before.value);
        }
        "min" | "max" | "step" => {
            clean(store, mem, r, &before.value);
            fields_go_by_value(mem, r);
        }
        "value" => {
            let is_clean = |held: &Control| held.has(flag::CLEANED);
            if states.held(r).is_some_and(is_clean) {
                node::control_mut(mem, r).value = Value::HOLE;
            }
            if node::control(mem, r).is_some_and(|held| held.value == Value::HOLE) {
                fields_go_by_value(mem, r);
            }
        }
        _ => {}
    }
}

/// The value of a range is another where the attributes that bound it are, and stays that whatever they are later.
fn clean(store: &Store, mem: &mut Mem, r: Ref<Node>, before: &str) {
    let states = States { store, mem };
    if !states.is_input(r, &["range"]) {
        return;
    }
    let value = states.sanitized(r, before);
    let is_dirty = |held: &Control| held.value != Value::HOLE && !held.has(flag::CLEANED);
    let is_dirty = states.held(r).is_some_and(is_dirty);
    let value = text::of_str(mem, value.as_deref().unwrap_or(before));
    let held = node::control_mut(mem, r);
    held.value = value;
    held.set(flag::CLEANED, !is_dirty);
}

/// A radio button that is checked came into a tree: the others of its group are no longer.
pub fn inserted(store: &Store, mem: &mut Mem, r: Ref<Node>) {
    let states = States { store, mem };
    let is_one = mem.get(r).is_a(Kind::Element) && states.is_input(r, &["radio"]);
    if is_one && states.is_checked(r) {
        check(store, mem, r, true, false);
    }
}

/// A tree was moved whose root is `root`: a control in it is of the form that the parser gave it no longer, unless that is in the
/// tree too. HTML §4.10.17.3 "reset the form owner".
pub fn moved(store: &Store, mem: &mut Mem, root: Ref<Node>, r: Ref<Node>) {
    let Some(held) = node::control(mem, r) else {
        return;
    };
    let above = |r: &Ref<Node>| mem.get(*r).parent().some();
    let lies_in = |r| std::iter::successors(Some(r), above).any(|r| r == root);
    if let Some(form) = held.form.some().filter(|form| !lies_in(*form)) {
        debug_assert!(form != r, "a form has no form of its own");
        node::control_mut(mem, r).form = Ref::NONE;
    } else if held.has(flag::GIVES) {
        // Those that did not move with their form.
        let states = States { store, mem };
        let all = states.tree(states.root(r));
        let is_left = |of: &Ref<Node>| {
            node::control(mem, *of).is_some_and(|held| held.form == r) && !lies_in(*of)
        };
        for of in all.filter(is_left).collect::<Vec<_>>() {
            node::control_mut(mem, of).form = Ref::NONE;
        }
    }
}

/// HTML §4.10.5, §4.10.7, §4.10.11 and §4.10.12, the "reset algorithm" of a control.
pub fn reset(store: &Store, mem: &mut Mem, r: Ref<Node>) {
    let states = States { store, mem };
    let options = match states.control(r) {
        Some("select") => states.options(r),
        Some("input" | "textarea" | "output") => Vec::new(),
        _ => return,
    };
    let is_checked = states.is_input(r, &["checkbox", "radio"]) && states.has(r, "checked");
    for r in options.into_iter().chain([r]) {
        if node::control(mem, r).is_some() {
            let held = node::control_mut(mem, r);
            held.value = Value::HOLE;
            fields_go_by_value(mem, r);
            let held = node::control_mut(mem, r);
            let own = flag::HELD | flag::DIRTY | flag::NONE | flag::PLACED | flag::CLEANED;
            held.set(own | flag::ON, false);
        }
        Changes::note(mem, r);
    }
    if is_checked {
        check(store, mem, r, true, false);
    }
}

/// The numbers next to this one that the steps of the control reach, twice itself where they reach it. `None`: there is no step.
pub fn stepped_near(states: States<'_>, r: Ref<Node>, number: f64) -> Option<[f64; 2]> {
    let (step, base) = states.step(r)?;
    let steps = (number - base) / step;
    let at = |steps: f64| settled(base + steps * step, step, base);
    if at(steps.round()) == number {
        return Some([number; 2]);
    }
    Some([at(steps.floor()), at(steps.ceil())])
}

/// Moves a number by steps: HTML §4.10.5.4 "stepUp(n)" and "stepDown(n)". `None`: there is no step.
pub fn stepped(states: States<'_>, r: Ref<Node>, by: f64) -> Option<Option<f64>> {
    let (step, base) = states.step(r)?;
    let [least, most] = states.bounds(r);
    let up = |v: f64| settled(base + ((v - base) / step).ceil() * step, step, base);
    let down = |v: f64| settled(base + ((v - base) / step).floor() * step, step, base);
    if let (Some(least), Some(most)) = (least, most)
        && (least > most || up(least) > most)
    {
        return Some(None);
    }
    let kind = states.input_type(r);
    let before = to_number(&kind, &states.input_value(r)).unwrap_or(0.0);
    let is_aligned = up(before) == before;
    let mut value = match by {
        by if is_aligned => settled(before + step * by, step, base),
        by if by > 0.0 => settled(up(before) + step * (by - 1.0), step, base),
        by => settled(down(before) + step * (by + 1.0), step, base),
    };
    if let Some(least) = least.filter(|least| value < *least) {
        value = up(least);
    }
    if let Some(most) = most.filter(|most| value > *most) {
        value = down(most);
    }
    let is_turned = by > 0.0 && value < before || by < 0.0 && value > before;
    Some((!is_turned).then_some(value))
}
