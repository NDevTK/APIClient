//! HTML §4.10.5.3.9 The list attribute: the options of a `datalist` below the field that a person writes in. Which are there, what the keys and
//! the pointer do and what the page hears are Chrome 159's, whose own list is one of the browser's window; how it looks here is ours.

use super::escaped;
use crate::state::States;
use crate::visit::Keys;
use renderer_dom::node::Node;
use renderer_dom::{Kind, Tree};
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::store::Store;
use renderer_js::text;

record! {
    /// How it stands.
    pub struct Suggested = 168 {
        gap: u16,
        /// Which one is selected, from 1 on, or 0 for none.
        pub selected: u32,
        /// How wide its field is.
        pub wide: u32,
        gap2: u32,
        /// The value of each and its label, or a hole where that says no more.
        options: List,
    }
}

/// What a key of the field's is while they are open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Takes {
    /// The field's own.
    No,
    /// Theirs: nobody else hears of it.
    Whole,
    /// It takes the one that is selected, and is the field's behind that or not.
    Accepts {
        goes_on: bool,
    },
    Closes,
}

/// The options of a list that are suggestions: HTML §4.10.8 The datalist element.
fn offered(states: States<'_>, list: Ref<Node>) -> impl Iterator<Item = (String, String)> {
    let options = states
        .tree(list)
        .skip(1)
        .filter(move |r| states.mem.get(*r).is_a(Kind::Element) && states.is_one(*r, &["option"]));
    let options = options.filter(move |r| !states.is_disabled(*r));
    let both = options.map(move |r| (states.option_value(r), states.option_label(r)));
    both.filter(|(value, _)| !value.is_empty())
}

/// HTMLInputElement::HasValidDataListOptions: whether a field has some, by which it has the arrow.
///
/// Residual. Not covered: a list whose options come behind the field's boxes. The next diff builds what Blink's DataListChanged does, by
/// which the fields of a list are laid out again as its options change. Absence shows as: such a field without its arrow.
pub fn takes(states: States<'_>, field: Ref<Node>) -> bool {
    const KINDS: [&str; 6] = ["text", "search", "url", "tel", "email", "number"];
    states.is_input(field, &KINDS)
        && states.has(field, "list")
        && states
            .suggestions(field)
            .is_some_and(|list| offered(states, list).next().is_some())
}

/// Whether the person may have them there now.
pub fn has(states: States<'_>, field: Ref<Node>) -> bool {
    takes(states, field) && !states.is_disabled(field) && !states.is_locked(field)
}

/// HTMLInputElement::FilteredDataListOptions: the options that have what is written in them, in their value or their label, each as the two.
pub fn of(states: States<'_>, field: Ref<Node>) -> Vec<(String, String)> {
    let Some(list) = states.suggestions(field).filter(|_| has(states, field)) else {
        return Vec::new();
    };
    let written = String::from_utf16_lossy(&states.written_in(field));
    let written = match is_several(states, field) {
        true => written.rsplit(',').next().unwrap_or_default().trim(),
        false => &written,
    };
    let written = written.to_lowercase();
    let fits = |of: &str| of.to_lowercase().contains(&written);
    offered(states, list)
        .filter(|(value, label)| fits(value) || fits(label))
        .collect()
}

fn is_several(states: States<'_>, field: Ref<Node>) -> bool {
    states.is_input(field, &["email"]) && states.has(field, "multiple")
}

/// What the field has once this one is taken: AutofillAgent::AcceptDataListSuggestion, which gives a field of several addresses another last one.
pub fn taken(states: States<'_>, field: Ref<Node>, value: &str) -> String {
    if !is_several(states, field) {
        return value.to_owned();
    }
    let written = String::from_utf16_lossy(&states.written_in(field));
    let Some((before, last)) = written.rsplit_once(',') else {
        return value.to_owned();
    };
    let space = &last[..last.len() - last.trim_start().len()];
    format!("{before},{space}{value}")
}

impl Suggested {
    /// These are they from now on. `is_first`: the first is selected.
    pub fn shows(&mut self, options: List, is_first: bool) {
        self.options = options;
        self.selected = is_first.into();
    }

    pub fn count(&self) -> u32 {
        self.options.len() / 2
    }

    /// The value of the one that is selected.
    pub fn value(&self, mem: &Mem) -> Option<Value> {
        let at = self.selected.checked_sub(1)?;
        self.options.get(mem, at * 2)
    }

    /// AutofillPopupControllerImpl::HandleKeyPressEvent.
    pub fn hears(&mut self, key: &str, keys: Keys) -> Takes {
        if keys.alt || keys.control || keys.meta {
            return Takes::No;
        }
        let last = self.count();
        self.selected = match (key, self.selected) {
            ("ArrowDown", at) => at % last + 1,
            ("ArrowUp", 0 | 1) => last,
            ("ArrowUp", at) => at - 1,
            ("PageUp", _) => 1,
            ("PageDown", _) => last,
            ("Escape", _) => return Takes::Closes,
            ("Enter" | "Tab", at) if at != 0 && !(key == "Tab" && keys.shift) => {
                return Takes::Accepts {
                    goes_on: key == "Tab",
                };
            }
            _ => return Takes::No,
        };
        Takes::Whole
    }

    pub fn markup(&self, store: &Store, mem: &Mem) -> String {
        let mut out = String::from("<div id=around><div id=all class=natural>");
        let text = |at| {
            let of = self.options.get(mem, at).filter(|of| *of != Value::HOLE)?;
            Some(escaped(&text::whole(store, mem, of).to_string()))
        };
        for at in 0..self.count() {
            let value = text(at * 2).expect("each has a value");
            let label = text(at * 2 + 1);
            let label = label.map(|label| format!("<div class=label>{label}</div>"));
            let is = if self.selected == at + 1 {
                " selected"
            } else {
                ""
            };
            out += &format!(
                "<div id=p{number} class=\"option{is}\" data-on=\"option {number}\">{value}{}</div>",
                label.unwrap_or_default(),
                number = at + 1
            );
        }
        out + "</div></div>"
    }
}

/// The cells of these.
pub fn cells(mem: &mut Mem, all: Vec<(String, String)>) -> List {
    let mut cells = Vec::new();
    for (value, label) in all {
        let own = text::of_str(mem, &value);
        let says = (label != value && !label.is_empty()).then(|| text::of_str(mem, &label));
        cells.extend([own, says.unwrap_or(Value::HOLE)]);
    }
    List::default().extend(mem, cells)
}

pub const SHEET: &str = include_str!("suggestions.css");
