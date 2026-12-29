//! The zone's one record of answered requests (fetch.rs), by which the tool's request identical to one already answered is
//! answered from that answer and never sent again.

use std::collections::HashMap;

use crate::fetch::{Act, Answer, Asker};

/// Every answered request, with whose it was and the newest answer it was given.
#[derive(Default)]
pub struct AnswerRecord {
    answers: HashMap<Act, (Asker, Result<Answer, String>)>,
}

impl AnswerRecord {
    /// `a`, the answer to `act` asked by `by`, kept: the visit's replaces any, and the
    /// tool's is kept only where no answer of the visit's is.
    pub fn keep_reply(&mut self, act: &Act, by: Asker, a: &Answer) {
        match self.answers.get(act) {
            Some((Asker::Person, ..)) if by != Asker::Person => {}
            _ => {
                self.answers.insert(act.clone(), (by, Ok(a.clone())));
            }
        }
    }

    /// No server answered it, for this reason, which stands until one does.
    pub fn keep_failure(&mut self, act: &Act, why: &str) {
        let of = self.answers.entry(act.clone());
        of.or_insert_with(|| (Asker::Solver, Err(why.to_owned())));
    }

    /// No answer to one of these stays.
    pub fn forgets(&mut self, is_its: impl Fn(&Act) -> bool) {
        self.answers.retain(|act, _| !is_its(act));
    }

    /// The answer to `act` as the tool asks it.
    pub fn reply_for(&self, act: &Act) -> Option<Result<Answer, String>> {
        self.answers.get(act).map(|(_, answer)| answer.clone())
    }
}
