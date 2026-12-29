//! What a path's turn is for, as far as others are for the same: by what those brought its own is guessed.

use renderer_heap::{Mem, Value};
use renderer_js::spot::{Spot, is_of_code, of};
use renderer_js::store::Store;
use renderer_js::unknown::{Question, as_unknown, behind};
use renderer_page::source::{is_item, replied_to};

/// Of what kind an arm is, as far as that says what its turns bring: a question by what it asks and of whose value, and anything else by what it is
/// an answer to.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub enum Purpose {
    /// The form of the question, and whose the value is.
    Asked(Form, Whose),
    Message,
    Click,
    Fill,
    Site,
    Call,
    Reply,
    Item,
    /// A path that came to something new in its last turn.
    Fresh,
    /// One that is there for no arm.
    #[default]
    None,
}

/// Whose a value is that a question is about.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Whose {
    /// An argument of a call that we made, or what stands in the scope of one.
    Calls,
    Reply,
    Item,
    /// The page computed it, of whichever.
    Computed,
    /// What the visit reads.
    Visit,
}

/// How a question asks.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Form {
    Truth,
    Nullish,
    Sort,
    Compare,
    Match,
    Json,
}

impl Purpose {
    pub fn asked(store: &Store, mem: &Mem, question: Question) -> Purpose {
        let whose = |v| Whose::is(store, mem, v);
        let (form, whose) = match behind(store, mem, question).0 {
            Question::Truth(v) => (Form::Truth, whose(v)),
            Question::Nullish(v) => (Form::Nullish, whose(v)),
            Question::Is(v, _) => (Form::Sort, whose(v)),
            Question::Compare(_, a, b) => (Form::Compare, whose(a).or(whose(b))),
            Question::Match(_, v, _) => (Form::Match, whose(v)),
            Question::Json(v) => (Form::Json, whose(v)),
        };
        Purpose::Asked(form, whose.unwrap_or(Whose::Computed))
    }
}

impl Whose {
    /// `None` where no source is it, nor has it in it.
    fn is(store: &Store, mem: &Mem, v: Value) -> Option<Whose> {
        let v = of(mem, v).map_or(v, |spot| Spot::place(store, mem, spot).0);
        let source = mem.get(as_unknown(v)?).source()?;
        let name = store.text(source).to_string();
        Some(match name.as_str() {
            name if is_of_code(name) => Whose::Calls,
            name if replied_to(name).is_some() => Whose::Reply,
            name if is_item(name) => Whose::Item,
            _ => Whose::Visit,
        })
    }
}
