//! Many questions at once, as where an element is looked for whose attributes hold units from outside: each name of a selector is
//! a question, and most have the answer that nothing changes.

use crate::pattern;
use crate::store::Store;
use crate::text;
use crate::unknown::{Question, fixed, known};
use renderer_content::code::Compare;
use renderer_heap::{Mem, Value};

/// The path's answers to the questions, or one that has to be asked first. Beside each stands the answer that the examples give.
/// Whoever runs again after a question asks for the same ones in the same order.
///
/// Questions about one value whose answer is no are asked as one, whether any of them is yes: a path where none is does not fork
/// at each. Their patterns have no groups of their own that they name.
pub fn answers(
    store: &Store,
    mem: &Mem,
    questions: &[(Question, bool)],
) -> Result<Vec<bool>, Question> {
    let mut any: Vec<(Value, Vec<String>)> = Vec::new();
    for (question, _) in questions.iter().filter(|question| !question.1) {
        let Some((v, pattern)) = as_pattern(store, mem, *question) else {
            continue;
        };
        match any.iter_mut().find(|any| any.0 == v) {
            Some((_, all)) => all.push(pattern),
            None => any.push((v, vec![pattern])),
        }
    }
    any.retain(|(_, all)| all.len() > 1);
    let any = any.into_iter().map(|(v, all)| {
        let pattern = format!("(?:{})", all.join(")|(?:"));
        (
            v,
            Question::Match(pattern::ready(store, &pattern, ""), v, 0),
        )
    });
    let any: Vec<(Value, Question)> = any.collect();
    let answer = |(question, likely): &(Question, bool)| {
        if let Some(answer) = fixed(store, mem, *question) {
            return Ok(answer);
        }
        let of = as_pattern(store, mem, *question).filter(|_| !likely);
        let any = of.and_then(|(v, _)| any.iter().find(|any| any.0 == v));
        match any.map(|(_, any)| (any, fixed(store, mem, *any))) {
            Some((_, Some(false))) => Ok(false),
            Some((any, None)) => Err(*any),
            Some((_, Some(true))) | None => Err(*question),
        }
    };
    questions.iter().map(answer).collect()
}

/// The question as a pattern of the texts that answer it with yes, and the value it is about.
fn as_pattern(store: &Store, mem: &Mem, question: Question) -> Option<(Value, String)> {
    match question {
        Question::Match(id, v, 0) => {
            let pattern = store.pattern(id);
            let plain = store.text(pattern.flags).is_empty() && pattern.group == 0;
            plain.then(|| (v, store.text(pattern.source).to_string()))
        }
        Question::Compare(Compare::StrictEqual, v, other) => {
            let other = known(mem, other).filter(|v| text::is_text(*v))?;
            let literal = pattern::literal(&text::whole(store, mem, other));
            Some((v, format!("^{literal}$")))
        }
        _ => None,
    }
}
