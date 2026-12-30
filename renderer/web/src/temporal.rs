//! HTML §4.10.5.1.7 to §4.10.5.1.11, the controls for dates and times, as Blink's MultipleFieldsTemporalInputTypeView has them with its
//! DateTimeEditElement: a field for each part of the value, of which one has the focus of the control, and a sign that opens the picker.
//!
//! What the person wrote stands in the control's `Edit`, and the value is made of that. Where a script or an attribute said the value, the
//! fields are read from it.
//!
//! The order of the fields, their placeholders and the names of the months are those of the browser's language, which is English of the United States,
//! whatever that of the page is, as in Chrome 159.

use crate::control::writes_value;
use crate::moment;
use crate::select_type::{Does, Fires, Typed};
use crate::state::States;
use crate::tasks;
use crate::visit::Keys;
use renderer_css::pseudo::{Element as Pseudo, state};
use renderer_dom::Tree;
use renderer_dom::control::{Edit, NO_FIELD, NO_NUMBER};
use renderer_dom::focus;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::pointed;
use renderer_heap::{Mem, Ref, Value};
use renderer_js::date;
use renderer_js::machine::Step;
use renderer_js::store::Store;
use renderer_js::text;
use renderer_layout::fields::{Drawn, Held, Part};

/// Which part of a value a field is: its place in `Edit::fields`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Year,
    /// From 1 on.
    Month,
    Day,
    Week,
    /// From 1 to 12.
    Hour,
    Minute,
    Second,
    Milli,
    /// 1 for the hours from noon on.
    Half,
}

type Numbers = [i32; 9];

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
const MINUTE: f64 = 60_000.0;
const HALVES: [&str; 2] = ["AM", "PM"];
/// DateComponents::MaximumYear.
const LAST_YEAR: i32 = 275_760;

/// The number of the sign in the box of the control, and that of the first field: see `Part::number`.
const SIGN: u32 = 1;
const FIRST: u32 = 2;

/// One of the fields.
#[derive(Clone, Copy, Debug)]
struct Field {
    kind: Kind,
    /// What the arrows go over, and what can be written at all.
    range: [i32; 2],
    limits: [i32; 2],
    /// DateTimeNumericFieldElement::Step, with its base.
    step: [i32; 2],
    /// Whether the page says the ends of the range.
    is_said: [bool; 2],
    /// It shows one of these instead of a number.
    names: &'static [&'static str],
    placeholder: &'static str,
}

enum Token {
    Field(Field),
    Text(&'static str),
}

/// The parts of a text that is a value of this type.
fn read(kind: &str, value: &str) -> Option<Numbers> {
    let number = moment::read(kind, value)?;
    let mut all = [NO_NUMBER; 9];
    let mut put = |of: Kind, text: &str| all[of as usize] = text.parse().unwrap_or(NO_NUMBER);
    let day = value.split(['T', ' ']).next().unwrap_or_default();
    if kind != "time" {
        let mut parts = day.split('-');
        let mut next = || parts.next().unwrap_or_default();
        put(Kind::Year, next());
        match kind {
            "week" => put(Kind::Week, next().trim_start_matches('W')),
            _ => put(Kind::Month, next()),
        }
        if matches!(kind, "date" | "datetime-local") {
            put(Kind::Day, next());
        }
    }
    if matches!(kind, "time" | "datetime-local") {
        let left = number.rem_euclid(86_400_000.0) as i32;
        let hour = left / 3_600_000;
        all[Kind::Hour as usize] = (hour + 11) % 12 + 1;
        all[Kind::Half as usize] = hour / 12;
        all[Kind::Minute as usize] = left / 60_000 % 60;
        all[Kind::Second as usize] = left / 1000 % 60;
        all[Kind::Milli as usize] = left % 1000;
    }
    Some(all)
}

/// BaseTemporalInputType::FormatDateTimeFieldsState: the value that these are, or an empty one where some are missing.
fn written(kind: &str, of: &Numbers) -> String {
    let get = |kind: Kind| Some(of[kind as usize]).filter(|number| *number >= 0);
    let day = || {
        let year = get(Kind::Year)?;
        Some(match kind {
            "week" => format!("{year:04}-W{:02}", get(Kind::Week)?),
            "month" => format!("{year:04}-{:02}", get(Kind::Month)?),
            _ => format!("{year:04}-{:02}-{:02}", get(Kind::Month)?, get(Kind::Day)?),
        })
    };
    let time = || {
        let hour = get(Kind::Hour)? % 12 + 12 * get(Kind::Half)?;
        let (second, milli) = (get(Kind::Second), get(Kind::Milli));
        let mut out = format!("{hour:02}:{:02}", get(Kind::Minute)?);
        if milli.is_some() || second.is_some() {
            out += &format!(":{:02}", second.unwrap_or(0));
        }
        if let Some(milli) = milli {
            out += &format!(".{milli:03}");
        }
        Some(out)
    };
    let whole = match kind {
        "time" => time(),
        "datetime-local" => day().zip(time()).map(|(day, time)| format!("{day}T{time}")),
        _ => day(),
    };
    let whole = whole.filter(|whole| moment::read(kind, whole).is_some());
    let whole = match kind {
        "datetime-local" => whole.and_then(|whole| moment::normalized(&whole)),
        _ => whole,
    };
    whole.unwrap_or_default()
}

/// The range that a field has of its own, or the one between these where all before it is the same in both and they are in order.
fn between(own: [i32; 2], ends: Option<[i32; 2]>) -> [i32; 2] {
    ends.filter(|[least, most]| least <= most).unwrap_or(own)
}

/// Range12From23: that of the twelve hours, by one of the day's.
fn of_twelve([least, most]: [i32; 2]) -> [i32; 2] {
    let is_in_half = most < 12 || least >= 12;
    let twelve = [least, most].map(|hour| (hour + 11) % 12 + 1);
    between([1, 12], is_in_half.then_some(twelve))
}

impl Field {
    /// DateTimeNumericFieldElement::FormatValue, or the name.
    fn shown(&self, number: i32) -> String {
        if !self.names.is_empty() {
            return self.names[(number - self.limits[0]) as usize].to_owned();
        }
        let digits = match self.limits[1] {
            1000.. => 4,
            100.. => 3,
            _ => 2,
        };
        format!("{number:0digits$}")
    }

    /// RoundUp or RoundDown.
    fn round(&self, number: i32, is_up: bool) -> i32 {
        let [step, base] = self.step;
        let of = number - base;
        let steps = match is_up {
            true => -(-of).div_euclid(step),
            false => of.div_euclid(step),
        };
        steps * step + base
    }

    /// The number behind an arrow up or down. `year`: the one that it is now.
    fn stepped(&self, now: Option<i32>, is_up: bool, year: i32) -> i32 {
        let end = usize::from(!is_up);
        let start = match self.kind {
            Kind::Year if !self.is_said[end] => year,
            _ => self.range[end],
        };
        let next = now.map_or(start, |now| if is_up { now + 1 } else { now - 1 });
        let next = self.round(next, is_up);
        match (self.range[0]..=self.range[1]).contains(&next) {
            true => next,
            false => self.round(self.range[end], is_up),
        }
    }
}

impl States<'_> {
    /// The type of an input that is one of these controls.
    pub fn temporal(self, r: Ref<Node>) -> Option<&'static str> {
        const TYPES: [&str; 5] = ["date", "datetime-local", "month", "time", "week"];
        let mut all = TYPES.into_iter();
        all.find(|kind| self.is_input(r, &[*kind]))
    }

    fn edit(&self, r: Ref<Node>) -> Option<&Edit> {
        let edit = node::control(self.mem, r)?.edit.some()?;
        Some(self.mem.get(edit))
    }

    fn numbers(self, r: Ref<Node>, kind: &str) -> Numbers {
        match self.edit(r).filter(|edit| edit.is_own != 0) {
            Some(edit) => edit.fields,
            None => read(kind, &self.input_value(r)).unwrap_or([NO_NUMBER; 9]),
        }
    }

    /// DateTimeEditBuilder: the fields with what stands between them.
    fn tokens(self, r: Ref<Node>, kind: &str) -> Vec<Token> {
        let ends = ["min", "max"].map(|name| read(kind, &self.text(r, name)?));
        let both = match ends {
            [Some(least), Some(most)] => Some([least, most]),
            _ => None,
        };
        let of = |kind: Kind| both.map(|ends| ends.map(|of| of[kind as usize]));
        let is_one = |range: [i32; 2]| range[0] == range[1];
        let is_same = |kind: Kind| of(kind).is_some_and(is_one);
        let has_time = matches!(kind, "time" | "datetime-local");
        let year = of(Kind::Year).filter(|_| is_same(Kind::Year));
        let months = between([1, 12], year.and(of(Kind::Month)));
        let weeks = between([1, 53], year.and(of(Kind::Week)));
        let days = year.filter(|_| is_same(Kind::Month)).and(of(Kind::Day));
        let days = between([1, 31], days);
        let hours = both
            .map(|ends| ends.map(|of| of[Kind::Hour as usize] % 12 + 12 * of[Kind::Half as usize]));
        let hours = hours.filter(|_| has_time && (kind == "time" || is_one(days)));
        let hours = between([0, 23], hours);
        let minutes = of(Kind::Minute).filter(|_| has_time && is_one(hours));
        let minutes = between([0, 59], minutes);
        let seconds = of(Kind::Second).filter(|_| is_one(minutes));
        let seconds = between([0, 59], seconds);
        let millis = of(Kind::Milli).filter(|_| is_one(seconds));
        let millis = between([0, 999], millis);
        let (step, base) = self.step(r).unwrap_or((MINUTE, 0.0));
        let plain = |kind: Kind, range: [i32; 2], limits: [i32; 2]| Field {
            kind,
            range,
            limits,
            step: [1, 0],
            is_said: [true; 2],
            names: &[],
            placeholder: "--",
        };
        // DateTimeEditBuilder::CreateStep, with how long a unit of the field is and how long all of them.
        let stepped = |field: Field, unit: f64, size: f64| {
            let step = if step % size == 0.0 { size } else { step };
            let fits = size % step == 0.0 && step % unit == 0.0;
            let base = (base / unit).floor() % (size / unit);
            let step = [(step / unit) as i32, base as i32];
            Token::Field(Field {
                step: if fits { step } else { field.step },
                ..field
            })
        };
        let year = |placeholder: &'static str| {
            let ends = ends.map(|of| of.map(|of| of[Kind::Year as usize]));
            let is_said = ends.map(|end| end.is_some());
            let range = [ends[0].unwrap_or(1), ends[1].unwrap_or(LAST_YEAR)];
            let is_turned = range[0] > range[1];
            let turned = |[first, last]: [bool; 2]| match is_turned {
                true => [last, first],
                false => [first, last],
            };
            Token::Field(Field {
                is_said: turned(is_said),
                placeholder,
                ..plain(
                    Kind::Year,
                    [range[0].min(range[1]), range[0].max(range[1])],
                    [1, LAST_YEAR],
                )
            })
        };
        let month = plain(Kind::Month, months, [1, 12]);
        let mut all = Vec::new();
        match kind {
            "week" => all.extend([
                Token::Text("Week "),
                Token::Field(plain(Kind::Week, weeks, [1, 53])),
                Token::Text(", "),
                year("----"),
            ]),
            "month" => all.extend([
                Token::Field(Field {
                    names: &MONTHS,
                    placeholder: "---------",
                    ..month
                }),
                Token::Text(" "),
                year("----"),
            ]),
            "time" => {}
            _ => all.extend([
                Token::Field(Field {
                    placeholder: "mm",
                    ..month
                }),
                Token::Text("/"),
                Token::Field(Field {
                    placeholder: "dd",
                    ..plain(Kind::Day, days, [1, 31])
                }),
                Token::Text("/"),
                year("yyyy"),
            ]),
        }
        if !has_time {
            return all;
        }
        if kind != "time" {
            all.push(Token::Text(", "));
        }
        // What the person writes adds no field, and takes none away.
        let held = self.edit(r).filter(|edit| edit.is_own != 0);
        let value = read(kind, &self.input_value(r)).filter(|_| held.is_none());
        let has = |kind: Kind| {
            held.is_some_and(|edit| edit.fields[kind as usize] != NO_FIELD)
                || value.is_some_and(|of| of[kind as usize] > 0)
        };
        // The least value is that of `min`, or one that has no part of a minute.
        let least = self.text(r, "min").and_then(|min| moment::read(kind, &min));
        let is_finer = |than: f64| least.unwrap_or(0.0) % than != 0.0 || step % than != 0.0;
        const SECOND: f64 = 1000.0;
        const HOUR: f64 = 60.0 * MINUTE;
        let hour = plain(Kind::Hour, of_twelve(hours), [1, 12]);
        all.push(stepped(hour, HOUR, 12.0 * HOUR));
        all.push(Token::Text(":"));
        let minute = plain(Kind::Minute, minutes, [0, 59]);
        all.push(stepped(minute, MINUTE, HOUR));
        if has(Kind::Second) || has(Kind::Milli) || is_finer(MINUTE) {
            all.push(Token::Text(":"));
            let second = plain(Kind::Second, seconds, [0, 59]);
            all.push(stepped(second, SECOND, MINUTE));
            if has(Kind::Milli) || is_finer(SECOND) {
                all.push(Token::Text("."));
                let milli = plain(Kind::Milli, millis, [0, 999]);
                let milli = Field {
                    placeholder: "---",
                    ..milli
                };
                all.push(stepped(milli, 1.0, SECOND));
            }
        }
        // CLDR has a narrow space there that no line breaks at.
        all.push(Token::Text("\u{202F}"));
        all.push(Token::Field(Field {
            names: &HALVES,
            ..plain(Kind::Half, [0, 1], [0, 1])
        }));
        all
    }

    fn fields(self, r: Ref<Node>, kind: &str) -> Vec<Field> {
        let all = self.tokens(r, kind).into_iter();
        let fields = all.filter_map(|of| match of {
            Token::Field(field) => Some(field),
            Token::Text(_) => None,
        });
        fields.collect()
    }

    /// Whether the person may write into it.
    pub fn is_written(self, r: Ref<Node>) -> bool {
        !self.is_disabled(r) && !self.has(r, "readonly")
    }

    /// Which of its parts has the focus that the control has. 0 for none.
    fn part(self, r: Ref<Node>) -> u32 {
        if !focus::is(self.mem, r) {
            return 0;
        }
        match self.edit(r).map_or(0, |edit| edit.part) {
            0 => FIRST,
            part => part,
        }
    }

    /// Whether it has fields for seconds and for thousandths of one.
    pub fn has_parts_of_minute(self, r: Ref<Node>) -> [bool; 2] {
        let kind = self.temporal(r).unwrap_or("date");
        let fields = self.fields(r, kind);
        [Kind::Second, Kind::Milli].map(|kind| fields.iter().any(|field| field.kind == kind))
    }

    /// Which of its fields has the focus, from 0 on.
    pub fn field_with_focus(self, r: Ref<Node>) -> Option<u32> {
        self.part(r).checked_sub(FIRST)
    }

    /// Whether its sign has the focus. As in Chrome 159 it is not `:focus` by that, though it is the active element.
    ///
    /// Residual. Not covered: a listener for the `change` that Tab from the last field brings, for which the control is still `:focus`. The next diff
    /// builds: the events of a field that is left before the next part has the focus. Absence shows as: `matches(':focus')` false in it.
    pub fn has_focus_on_sign(self, r: Ref<Node>) -> bool {
        let edit = self.edit(r).filter(|edit| edit.part == SIGN);
        edit.is_some() && self.temporal(r).is_some()
    }

    /// In which of `pseudo::state` the part of this number of a control is.
    pub fn of_part(self, r: Ref<Node>, number: u32) -> u16 {
        if number == 0 {
            return 0;
        }
        let [over, active] = pointed::parts(self.mem, r).map(|part| part == Some(number));
        let has_focus = self.temporal(r).is_some() && self.part(r) == number;
        let is_seen = has_focus && focus::is_visible(self.mem, self.mem.get(r).owner());
        let all = [
            (over, state::HOVER),
            (active, state::ACTIVE),
            (has_focus, state::FOCUS),
            (is_seen, state::FOCUS_VISIBLE),
        ];
        all.iter().filter(|(is, _)| *is).map(|(_, bit)| bit).sum()
    }

    /// The boxes in the control: MultipleFieldsTemporalInputTypeView::CreateShadowSubtree.
    pub fn holds_of_temporal(self, r: Ref<Node>, kind: &str) -> Vec<Held> {
        let text = |of: &str| Held::Text(of.encode_utf16().collect());
        let units = |of: String| -> Vec<u16> { of.encode_utf16().collect() };
        let named = |name: &'static str, holds: Vec<Held>| Part::new((Pseudo::Webkit, name), holds);
        let (numbers, tokens) = (self.numbers(r, kind), self.tokens(r, kind));
        let focused = self.part(r);
        let typed = self.edit(r).map(|edit| self.typed(edit));
        let (mut wide, mut holds, mut number) = (Vec::new(), Vec::new(), FIRST);
        let mut count = 0;
        for token in tokens {
            let field = match token {
                Token::Text(of) => {
                    wide.push(vec![units(of.to_owned())]);
                    holds.push(Held::Part(named(
                        "-webkit-datetime-edit-text",
                        vec![text(of)],
                    )));
                    continue;
                }
                Token::Field(field) => field,
            };
            let own = numbers[field.kind as usize];
            let own = (own != NO_NUMBER).then(|| field.shown(own));
            let typed = typed.as_ref().filter(|_| number == focused);
            let typed = typed.filter(|_| field.names.is_empty());
            let typed = typed.and_then(|typed| typed.text.parse::<i32>().ok());
            let seen = typed.map(|typed| field.shown(typed)).or(own.clone());
            // DateTimeNumericFieldElement::MaximumWidth, and that of the ones with names.
            let widest = match field.names {
                [] => vec![field.shown(field.range[1])],
                names => names.iter().map(|name| (*name).to_owned()).collect(),
            };
            let widest = widest.into_iter().chain(own);
            let widest = widest.chain([field.placeholder.to_owned()]);
            wide.push(widest.map(units).collect());
            count += 1;
            let name = match field.kind {
                Kind::Year => "-webkit-datetime-edit-year-field",
                Kind::Month => "-webkit-datetime-edit-month-field",
                Kind::Day => "-webkit-datetime-edit-day-field",
                Kind::Week => "-webkit-datetime-edit-week-field",
                Kind::Hour => "-webkit-datetime-edit-hour-field",
                Kind::Minute => "-webkit-datetime-edit-minute-field",
                Kind::Second => "-webkit-datetime-edit-second-field",
                Kind::Milli => "-webkit-datetime-edit-millisecond-field",
                Kind::Half => "-webkit-datetime-edit-ampm-field",
            };
            let seen = seen.unwrap_or_else(|| field.placeholder.to_owned());
            holds.push(Held::Part(Part {
                number,
                ..named(name, vec![text(&seen)])
            }));
            number += 1;
        }
        let around = named("-webkit-datetime-edit-fields-wrapper", holds);
        let edit = Part {
            wide: Some((wide, 2 * count)),
            ..named("-webkit-datetime-edit", vec![Held::Part(around)])
        };
        let sign = Part {
            number: SIGN,
            drawn: Some(match kind {
                "time" => Drawn::Clock,
                _ => Drawn::Calendar,
            }),
            ..named("-webkit-calendar-picker-indicator", Vec::new())
        };
        let holds = vec![Held::Part(edit), Held::Part(sign)];
        vec![Held::Part(Part::new((Pseudo::DateParts, ""), holds))]
    }

    fn typed(self, edit: &Edit) -> Typed {
        let typed = Some(edit.typed).filter(|typed| *typed != Value::HOLE);
        let text = typed.map(|typed| text::whole(self.store, self.mem, typed).to_string());
        Typed {
            text: text.unwrap_or_default(),
            at: edit.typed_at,
            repeats: edit.repeats != 0,
        }
    }

    /// HTML §4.10.21.3 "suffering from bad input": something stands in it that is no whole value.
    pub fn is_half_written(self, r: Ref<Node>) -> bool {
        let Some(kind) = self.temporal(r) else {
            return false;
        };
        let has_one = || self.numbers(r, kind).iter().any(|of| *of >= 0);
        self.edit(r).is_some_and(|edit| edit.is_own != 0)
            && self.input_value(r).is_empty()
            && has_one()
    }
}

/// Which way the focus goes among the parts of the control, and how: by the arrows it stays among the fields.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goes {
    Arrow(bool),
    Tab(bool),
}

/// The control's `Edit` with what stands in its fields now.
fn edited(store: &Store, mem: &mut Mem, r: Ref<Node>, kind: &str) -> Ref<Edit> {
    let states = States { store, mem };
    let numbers = states.numbers(r, kind);
    let mut fields = [NO_FIELD; 9];
    for field in states.fields(r, kind) {
        let place = field.kind as usize;
        fields[place] = numbers[place];
    }
    let edit = Edit::of(mem, r);
    let of = mem.edit(edit);
    if of.is_own == 0 {
        (of.is_own, of.fields) = (1, fields);
    }
    edit
}

/// Has these numbers stand in the fields, and the value be made of them: MultipleFieldsTemporalInputTypeView::EditControlValueChanged.
fn writes(store: &Store, mem: &mut Mem, r: Ref<Node>, kind: &str, to: &[(Kind, i32)]) -> Fires {
    let edit = edited(store, mem, r, kind);
    for (kind, number) in to {
        mem.edit(edit).fields[*kind as usize] = *number;
    }
    Changes::note(mem, r);
    let old = States { store, mem }.input_value(r);
    let new = written(kind, &mem.get(edit).fields);
    if old == new {
        return Fires::Nothing;
    }
    let new = text::of_str(mem, &new);
    writes_value(mem, r, new);
    Fires::Both
}

/// SetValueAsInteger: a number comes into the field, from the keys or by an arrow.
fn puts(
    store: &Store,
    mem: &mut Mem,
    (r, kind): (Ref<Node>, &str),
    of: &Field,
    number: i32,
) -> Fires {
    let [least, most] = of.limits;
    if of.kind != Kind::Hour {
        return writes(store, mem, r, kind, &[(of.kind, number.clamp(least, most))]);
    }
    let hour = (number.clamp(0, 24) + 11) % 12 + 1;
    let half = (number > 12).then_some((Kind::Half, 1));
    let all: Vec<_> = half.into_iter().chain([(of.kind, hour)]).collect();
    writes(store, mem, r, kind, &all)
}

/// The keys before count no longer: what they wrote is the number of the field, as far as it can be one.
fn settles(store: &Store, mem: &mut Mem, r: Ref<Node>, kind: &str) -> Fires {
    let states = States { store, mem };
    let edit = node::control(mem, r).and_then(|held| held.edit.some());
    let Some(edit) = edit else {
        return Fires::Nothing;
    };
    let typed = states.typed(mem.get(edit)).text;
    let at = states.part(r).checked_sub(FIRST);
    let field = at.and_then(|at| states.fields(r, kind).get(at as usize).copied());
    mem.edit(edit).typed = Value::HOLE;
    let number = typed.parse::<i32>().ok();
    match field.filter(|field| field.names.is_empty()).zip(number) {
        Some((field, number)) => puts(store, mem, (r, kind), &field, number),
        None => Fires::Nothing,
    }
}

/// The focus goes on among the parts of the control, or none of them has it: then it goes on in the page.
pub fn goes(store: &Store, mem: &mut Mem, r: Ref<Node>, way: Goes) -> Option<Fires> {
    let states = States { store, mem };
    let kind = states.temporal(r).filter(|_| focus::is(mem, r))?;
    let count = states.fields(r, kind).len() as u32;
    // The sign is behind the fields.
    let own = match states.part(r) {
        SIGN => count,
        at => at - FIRST,
    };
    let (is_on, last) = match way {
        Goes::Arrow(_) if own == count => return None,
        Goes::Arrow(is_on) => (is_on, count),
        Goes::Tab(is_on) => (is_on, count + u32::from(states.is_written(r))),
    };
    let next = if is_on { own + 1 } else { own.checked_sub(1)? };
    if next >= last {
        return None;
    }
    let fires = settles(store, mem, r, kind);
    let edit = Edit::of(mem, r);
    mem.edit(edit).part = if next == count { SIGN } else { FIRST + next };
    Changes::note(mem, r);
    Some(fires)
}

/// The control gets the focus by Tab, `is_on` as it goes on and not back.
pub fn enters(store: &Store, mem: &mut Mem, r: Ref<Node>, is_on: bool) {
    let states = States { store, mem };
    let Some(kind) = states.temporal(r).filter(|_| !is_on) else {
        return;
    };
    let last = FIRST + states.fields(r, kind).len() as u32 - 1;
    let part = if states.is_written(r) { SIGN } else { last };
    let edit = Edit::of(mem, r);
    mem.edit(edit).part = part;
}

/// The control lost the focus. Whether that changes its value.
pub fn leaves(store: &Store, mem: &mut Mem, r: Ref<Node>) -> bool {
    let Some(kind) = (States { store, mem }).temporal(r) else {
        return false;
    };
    let fires = settles(store, mem, r, kind);
    if let Some(edit) = node::control(mem, r).and_then(|held| held.edit.some()) {
        mem.edit(edit).part = 0;
    }
    fires != Fires::Nothing
}

/// The button of the pointer went down on this part of the control, which has the focus now.
pub fn presses(store: &Store, mem: &mut Mem, r: Ref<Node>, part: u32) -> Fires {
    let Some(kind) = (States { store, mem }).temporal(r) else {
        return Fires::Nothing;
    };
    if part == 0 || !focus::is(mem, r) || part == (States { store, mem }).part(r) {
        return Fires::Nothing;
    }
    let fires = settles(store, mem, r, kind);
    let edit = Edit::of(mem, r);
    mem.edit(edit).part = part;
    Changes::note(mem, r);
    fires
}

/// Whether a click on this part opens the picker.
pub fn opens_by(states: States<'_>, r: Ref<Node>, part: u32) -> bool {
    part == SIGN && states.temporal(r).is_some() && states.is_written(r)
}

/// DateTimeFieldElement::DefaultKeyboardEventHandler for a key that goes down in the control, and what of it the control does before.
pub fn keydown(s: &mut Step<'_, '_>, r: Ref<Node>, key: &str, keys: Keys) -> Option<Does> {
    let store: &Store = s.interpreter.store;
    let states = States { store, mem: s.mem };
    let kind = states.temporal(r)?;
    let is_written = states.is_written(r);
    let is_at_sign = states.part(r) == SIGN;
    let opens = key == "ArrowDown" && keys.alt || matches!(key, "F4" | " ");
    if is_written && opens && !is_at_sign {
        return Some(Does::Opens);
    }
    if let "ArrowLeft" | "ArrowRight" = key {
        let way = Goes::Arrow(key == "ArrowRight");
        return goes(store, s.mem, r, way).map(Does::Fires);
    }
    let at = states.part(r).checked_sub(FIRST).filter(|_| is_written)?;
    let field = *states.fields(r, kind).get(at as usize)?;
    let fires = match key {
        "Backspace" | "Delete" => {
            let edit = edited(store, s.mem, r, kind);
            s.mem.edit(edit).typed = Value::HOLE;
            writes(store, s.mem, r, kind, &[(field.kind, NO_NUMBER)])
        }
        "ArrowUp" | "ArrowDown" => {
            let edit = edited(store, s.mem, r, kind);
            s.mem.edit(edit).typed = Value::HOLE;
            let numbers = s.mem.get(edit).fields;
            let number = numbers[field.kind as usize];
            let now = Some(number).filter(|now| *now != NO_NUMBER);
            let time = tasks::local(s.interpreter, s.mem);
            let is_up = key == "ArrowUp";
            let next = field.stepped(now, is_up, date::parts(time).year as i32);
            // DateTimeHour12FieldElement::NotifyOwnerIfStepUpRollOver and its other: the hours go on into the other half of the day.
            let step = if is_up { field.step[0] } else { -field.step[0] };
            let is_over = field.kind == Kind::Hour
                && now.is_some_and(|now| {
                    let edge = if is_up { next == 12 } else { now == 12 };
                    now + step == next && next != now && edge
                });
            let half = i32::from(numbers[Kind::Half as usize] == 0);
            let half = is_over.then_some((Kind::Half, half));
            let all: Vec<_> = half.into_iter().chain([(field.kind, next)]).collect();
            writes(store, s.mem, r, kind, &all)
        }
        _ => return None,
    };
    Some(Does::Fires(fires))
}

/// The same for the text that a key writes.
pub fn keypress(s: &mut Step<'_, '_>, r: Ref<Node>, typed: &str) -> Option<Does> {
    let store: &Store = s.interpreter.store;
    let states = States { store, mem: s.mem };
    let kind = states.temporal(r)?;
    let (at, is_written) = (states.part(r), states.is_written(r));
    if at == SIGN && is_written && matches!(typed, "\r" | " ") {
        return Some(Does::Opens);
    }
    if typed == "\r" {
        return Some(Does::Submits);
    }
    let at = at.checked_sub(FIRST).filter(|_| is_written)?;
    let field = *states.fields(r, kind).get(at as usize)?;
    let letter = typed.chars().next()?;
    let edit = edited(store, s.mem, r, kind);
    let states = States { store, mem: s.mem };
    let mut before = states.typed(s.mem.get(edit));
    if !field.names.is_empty() {
        if letter < ' ' {
            return None;
        }
        let now = tasks::now(s.interpreter, s.mem);
        // Two that are chosen between begin alike again with each letter.
        let is_going = field.kind != Kind::Half && before.is_going(now);
        let number = s.mem.get(edit).fields[field.kind as usize] - field.limits[0];
        let name = |at: usize| Some(field.names[at].to_owned());
        let all = (field.names.len(), number.max(0) as usize);
        let found = before.look(all, &name, (letter, is_going, now));
        let found = found.or_else(|| {
            let place = before.text.parse::<usize>().ok()?.checked_sub(1)?;
            (place < field.names.len()).then_some(place)
        });
        keeps(s.mem, edit, before);
        let fires = found.map_or(Fires::Nothing, |at| {
            let number = at as i32 + field.limits[0];
            writes(store, s.mem, r, kind, &[(field.kind, number)])
        });
        return Some(Does::Fires(fires));
    }
    if !letter.is_ascii_digit() {
        return None;
    }
    // DateTimeNumericFieldElement::HandleKeyboardEvent.
    let most = field.shown(field.range[1]).len();
    let kept = before.text.len().min(most - 1);
    let text = before.text.split_off(before.text.len() - kept);
    let text = format!("{text}{letter}");
    let number = text.parse::<i32>().expect("a few digits");
    let is_full = text.len() >= most || number * 10 > field.limits[1];
    keeps(s.mem, edit, Typed { text, ..before });
    let fires = match number >= field.limits[0] {
        true => puts(store, s.mem, (r, kind), &field, number),
        false => writes(store, s.mem, r, kind, &[(field.kind, NO_NUMBER)]),
    };
    if is_full {
        goes(store, s.mem, r, Goes::Arrow(true));
    }
    Some(Does::Fires(fires))
}

fn keeps(mem: &mut Mem, edit: Ref<Edit>, typed: Typed) {
    let text = text::of_str(mem, &typed.text);
    let of = mem.edit(edit);
    (of.typed, of.typed_at) = (text, typed.at);
    of.repeats = typed.repeats.into();
}
