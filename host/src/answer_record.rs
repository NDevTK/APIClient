//! The zone's one record of answered requests (fetch.rs), by which the tool's request identical to one already answered is
//! answered from that answer and never sent again.

use std::collections::HashMap;

use apiclient_zone::egress_policy::Answerer;

use crate::fetch::{Act, Answer};

/// Every answered request, with whose it was and the newest answer it was given.
#[derive(Default)]
pub struct AnswerRecord {
    answers: HashMap<Act, (Answerer, Answer)>,
}

impl AnswerRecord {
    /// `a`, the answer to `act` of answerer `by`, kept: the visit's replaces any, and the
    /// tool's is kept only where no answer is.
    pub fn keep_reply(&mut self, act: &Act, by: Answerer, a: &Answer) {
        match self.answers.get(act) {
            Some((Answerer::Person, ..)) if by != Answerer::Person => {}
            _ => {
                self.answers.insert(act.clone(), (by, a.clone()));
            }
        }
    }

    /// No answer to one of these stays.
    pub fn forgets(&mut self, is_its: impl Fn(&Act) -> bool) {
        self.answers.retain(|act, _| !is_its(act));
    }

    /// The answer to `act` as the tool asks it.
    pub fn reply_for(&self, act: &Act) -> Option<Answer> {
        self.answers.get(act).map(|(_, answer)| answer.clone())
    }
}
