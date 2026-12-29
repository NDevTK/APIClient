//! The suggestions of a control for a date or a time that names a `datalist`, as Blink's suggestion_picker.js has them: a line for each that the control
//! may have, and one that opens the picker which the control has without them.

use super::{Then as Does, escaped};
use crate::control::{of_number, stepped_near, to_number};
use crate::state::States;
use crate::validity;
use crate::visit::Keys;
use renderer_dom::node::Node;
use renderer_dom::{Kind, Tree};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::store::Store;
use renderer_js::text;

record! {
    /// How they stand.
    pub struct Choices = 51 {
        gap: u16,
        /// The line that has the focus, from 1 on, or 0 for none, and how many there are with the one for the picker, which is the last.
        pub focus: u32,
        pub count: u32,
        /// 1 where the pointer brought the focus.
        by_pointer: u32,
        /// How wide the control is.
        pub wide: u32,
        gap2: u32,
        /// The value of each, how it is written, and its label or a hole.
        options: List,
    }
}

/// How many lines are seen without a scroll: NUMBER_OF_VISIBLE_ENTRIES.
const SEEN: u32 = 20;
/// How high one is, and how much of one is not enough to be seen: VISIBLE_ENTRY_THRESHOLD_HEIGHT.
const HIGH: f64 = 32.0;
const EDGE: f64 = 4.0;
/// The border of the list with its padding, on each side.
const AROUND: f64 = 5.0;

/// HTMLInputElement::SetupDateTimeChooserParameters: the options that the control takes, each with its value, how that is written, and its label.
pub fn of(states: States<'_>, field: Ref<Node>, kind: &str) -> Vec<[String; 3]> {
    let Some(list) = states.suggestions(field) else {
        return Vec::new();
    };
    let options = states
        .tree(list)
        .skip(1)
        .filter(|r| states.mem.get(*r).is_a(Kind::Element) && states.is_one(*r, &["option"]));
    let options = options.filter(|r| !states.is_disabled(*r));
    let all = options.filter_map(|r| {
        let value = states.option_value(r);
        let number = to_number(kind, &value)?;
        let is_out = states.is_beyond(field, kind, number).contains(&true);
        let is_between =
            stepped_near(states, field, number).is_some_and(|[below, above]| below != above);
        if is_out || is_between {
            return None;
        }
        let label = states.option_label(r);
        let label = if label == value { String::new() } else { label };
        Some([
            of_number(kind, number),
            validity::shown(kind, number, states.has_seconds(field)),
            label,
        ])
    });
    all.collect()
}

impl Choices {
    pub fn begins(&mut self, options: List, wide: u32) {
        (self.count, self.options, self.wide) = (options.len() / 3 + 1, options, wide);
    }

    pub fn markup(&self, store: &Store, mem: &Mem) -> String {
        let text = |at| {
            let of = self.options.get(mem, at).filter(|of| *of != Value::HOLE)?;
            Some(escaped(&text::whole(store, mem, of).to_string()))
        };
        let line = |at: u32, title: &str, label: Option<String>| {
            let label = label.map(|label| format!("<span class=note>{label}</span>"));
            format!(
                "<li id=p{at} class=suggestion-list-entry tabindex=0 data-on=\"choice {at}\"><span class=content><span class=title>{title}</span>{}</span></li>",
                label.unwrap_or_default()
            )
        };
        let long = if self.is_long() { " long" } else { "" };
        let mut out = format!("<ul id=all class=\"suggestion-list measuring-width{long}\">");
        for at in 0..self.count - 1 {
            let title = text(at * 3 + 1).expect("each is written");
            out += &line(at + 1, &title, text(at * 3 + 2));
        }
        out + &line(self.count, "Other\u{2026}", None) + "</ul>"
    }

    pub fn is_long(&self) -> bool {
        self.count > SEEN
    }

    /// The class of the list once it is known how wide it is.
    pub fn class(&self) -> &'static str {
        if self.is_long() {
            "suggestion-list long"
        } else {
            "suggestion-list"
        }
    }

    /// `handleBodyKeyDown_`, but for Enter and for a page up or down: `takes` and `turns`.
    pub fn key(&mut self, key: &str, keys: Keys) -> Does {
        let next = match key {
            "Escape" => return Does::Closes,
            "ArrowUp" if self.focus == 0 => self.count,
            "ArrowUp" => self.focus.max(2) - 1,
            "Tab" if keys.shift => self.focus.max(2) - 1,
            "ArrowDown" | "Tab" => (self.focus + 1).min(self.count),
            _ => return Does::Nothing,
        };
        self.by_pointer = 0;
        self.goes(next)
    }

    fn goes(&mut self, to: u32) -> Does {
        match std::mem::replace(&mut self.focus, to) == to {
            true => Does::Nothing,
            false => Does::Draws,
        }
    }

    /// The pointer is over this line, or over none.
    pub fn moves(&mut self, over: Option<u32>) -> Does {
        self.by_pointer = over.is_some().into();
        self.goes(over.unwrap_or(0))
    }

    /// Whether a line that has the focus comes into view, as it does by a key alone.
    pub fn is_by_key(&self) -> bool {
        self.by_pointer == 0 && self.focus != 0
    }

    /// PageUp and PageDown, of a list that is scrolled so far and shows so much: how far it is then.
    pub fn turns(&mut self, is_on: bool, [at, seen]: [f64; 2]) -> f64 {
        let most = f64::from(self.count) * HIGH + 2.0 * (AROUND - 1.0) - seen;
        let by = if is_on { seen } else { -seen };
        let to = (at + by).clamp(0.0, most.max(0.0));
        if self.by_pointer == 0 {
            // Where a line begins is counted from the edge of the window, and how far the list goes with its border.
            let first = ((to + EDGE - AROUND) / HIGH).floor().max(0.0) as u32 + 1;
            let last = ((to + seen + 2.0 - EDGE - AROUND) / HIGH).ceil() as u32;
            self.focus = if is_on { last } else { first }.clamp(1, self.count);
        }
        to
    }

    /// `selectEntry_`, of the line that has the focus.
    pub fn takes(&self, mem: &Mem, store: &Store) -> Does {
        match self.focus {
            0 => Does::Nothing,
            last if last == self.count => Does::Others,
            at => {
                let value = self.options.get(mem, (at - 1) * 3).expect("each has one");
                Does::Takes(text::whole(store, mem, value).to_string())
            }
        }
    }
}

/// The cells of these.
pub fn cells(mem: &mut Mem, all: &[[String; 3]]) -> List {
    let mut cells = Vec::new();
    for [value, title, label] in all {
        cells.extend([value, title].map(|of| text::of_str(mem, of)));
        cells.push(match label.is_empty() {
            true => Value::HOLE,
            false => text::of_str(mem, label),
        });
    }
    List::default().extend(mem, cells)
}

pub const SHEET: &str = include_str!("choices.css");
