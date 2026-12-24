//! The zone's one record of answered requests (fetch.rs), by which a request identical to one already answered is answered from
//! that answer and never sent again: a solving world's identical to one the person's unforced run had answered.

use std::collections::HashMap;

use apiclient_zone::egress_policy::Answerer;

use crate::fetch::{Act, Answer, Stop};

/// Every answered request, with whose it was, the newest answer it was given and the grant its send relied on.
#[derive(Default)]
pub struct AnswerRecord {
    answers: HashMap<Act, (Answerer, Answer, Option<String>)>,
    /// The person's requests the newest of which ended with no reply, and with what.
    stops: HashMap<Act, Stop>,
}

impl AnswerRecord {
    /// `a`, the answer to `act` of answerer `by`, kept with the grant its send relied on: the person's replaces any, and the
    /// tool's is kept only where no answer is.
    pub fn keep_reply(&mut self, act: &Act, by: Answerer, a: &Answer, grant: Option<String>) {
        debug_assert!(
            by != Answerer::Record,
            "a re-execution's act was performed; the person's record answers it and it never leaves"
        );
        debug_assert!(
            by == Answerer::Tool || grant.is_none(),
            "the person's act was admitted by a widening; a default arm admits every act of the person's instance"
        );
        if by == Answerer::Person {
            self.stops.remove(act);
        }
        match self.answers.get(act) {
            Some((Answerer::Person, ..)) if by != Answerer::Person => {}
            _ => {
                self.answers.insert(act.clone(), (by, a.clone(), grant));
            }
        }
    }

    /// The person's request `act` ended with `s` and no reply.
    pub fn keep_stop(&mut self, act: &Act, s: Stop) {
        self.stops.insert(act.clone(), s);
    }

    /// The answer to `act` as `asker` asks it, the tool or a re-execution, with its grant: the person's answers both, and the
    /// tool's own only the tool. A re-execution is answered with what stopped the person's as well, which its world read in the
    /// reply's place.
    #[allow(clippy::type_complexity)]
    pub fn reply_for(
        &self,
        act: &Act,
        asker: Answerer,
    ) -> Option<(Result<Answer, Stop>, Option<String>)> {
        debug_assert!(
            asker != Answerer::Person,
            "the person's act was asked for a record; it is performed and recorded"
        );
        if let Some(s) = self.stops.get(act).filter(|_| asker == Answerer::Record) {
            return Some((Err(s.clone()), None));
        }
        let (by, a, grant) = self.answers.get(act)?;
        (*by == Answerer::Person || asker == Answerer::Tool).then(|| (Ok(a.clone()), grant.clone()))
    }
}
