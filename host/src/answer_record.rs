//! The zone's one record of answered acts, by which an act identical to one already answered is answered from that
//! answer and never performed again: a fetch's exchange (fetch.rs) and a cross-agent operation (operations.rs),
//! the two kinds of act that reach another party's state and come back with an answer. A solving world's request
//! identical to one the person's unforced run had answered is served from this record, whichever kind it is.

use std::collections::HashMap;

use apiclient_zone::egress_policy::Answerer;

use crate::fetch::{Act, Answer, Stop};
use crate::operations::OperationAct;

/// An answered act's identity: the request a fetch's hop sends, or the operation an instance asks of a document
/// another instance holds.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Identity {
    Fetch(Act),
    Operation(OperationAct),
}

/// What answered it: a fetch's reply, or the one completion the person's performing timeline computed, in
/// remote_object.c's completion grammar.
#[derive(Clone, Debug)]
enum Recorded {
    Reply(Answer),
    Completion(String),
}

/// Every answered act, with whose act it was, the newest answer it was given and the grant its send relied on.
#[derive(Default)]
pub struct AnswerRecord {
    answers: HashMap<Identity, (Answerer, Recorded, Option<String>)>,
    /// The person's acts the newest of which ended with no reply, and with what.
    stops: HashMap<Act, Stop>,
}

impl AnswerRecord {
    /// `r`, the answer to act `id` of answerer `by`, kept with the grant its send relied on: the person's replaces
    /// any, and the tool's is kept only where no answer is.
    fn keep(&mut self, id: Identity, by: Answerer, r: Recorded, grant: Option<String>) {
        debug_assert!(
            by != Answerer::Record,
            "a re-execution's act was performed; the person's record answers it and it never leaves"
        );
        debug_assert!(
            by == Answerer::Tool || grant.is_none(),
            "the person's act was admitted by a widening; a default arm admits every act of the person's instance"
        );
        match self.answers.get(&id) {
            Some((Answerer::Person, ..)) if by != Answerer::Person => {}
            _ => {
                self.answers.insert(id, (by, r, grant));
            }
        }
    }

    /// The record of act `id` that answers an act of `asker`, the tool or a re-execution, with its grant: the
    /// person's answer answers both, and the tool's own answer answers only the tool.
    fn recorded_for(&self, id: &Identity, asker: Answerer) -> Option<(&Recorded, Option<&String>)> {
        debug_assert!(
            asker != Answerer::Person,
            "the person's act was asked for a record; it is performed and recorded"
        );
        match self.answers.get(id) {
            Some((by, r, g)) if *by == Answerer::Person || asker == Answerer::Tool => {
                Some((r, g.as_ref()))
            }
            Some(_) | None => None,
        }
    }

    pub fn keep_reply(&mut self, act: &Act, by: Answerer, a: &Answer, grant: Option<String>) {
        if by == Answerer::Person {
            self.stops.remove(act);
        }
        self.keep(
            Identity::Fetch(act.clone()),
            by,
            Recorded::Reply(a.clone()),
            grant,
        );
    }

    /// The person's act ended with `s` and no reply.
    pub fn keep_stop(&mut self, act: &Act, s: Stop) {
        self.stops.insert(act.clone(), s);
    }

    /// The reply to `act`, or for a re-execution what stopped the person's, which its world read in the reply's place. The
    /// tool's own act is not answered by it.
    #[allow(clippy::type_complexity)]
    pub fn reply_for(
        &self,
        act: &Act,
        asker: Answerer,
    ) -> Option<(Result<Answer, Stop>, Option<String>)> {
        if let Some(s) = self.stops.get(act).filter(|_| asker == Answerer::Record) {
            return Some((Err(s.clone()), None));
        }
        let (r, g) = self.recorded_for(&Identity::Fetch(act.clone()), asker)?;
        let Recorded::Reply(a) = r else {
            unreachable!("a fetch's identity holds a reply: keep_reply writes the two together")
        };
        Some((Ok(a.clone()), g.cloned()))
    }

    /// The person's timeline's completion of operation `op`. Only the person's is kept: the person's instance runs
    /// one timeline of each document (main.c's observed world does not fork), so its completion is one input,
    /// while a solving performer's completions are facts about its timelines, each forking the asker.
    pub fn keep_completion(&mut self, op: &OperationAct, completion: &str) {
        self.keep(
            Identity::Operation(op.clone()),
            Answerer::Person,
            Recorded::Completion(completion.to_owned()),
            None,
        );
    }

    pub fn completion_for(&self, op: &OperationAct, asker: Answerer) -> Option<String> {
        let (r, _) = self.recorded_for(&Identity::Operation(op.clone()), asker)?;
        let Recorded::Completion(c) = r else {
            unreachable!(
                "an operation's identity holds a completion: keep_completion writes the two together"
            )
        };
        Some(c.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The person's completion of an operation answers the tool's and a re-execution's identical operation,
    /// whatever timeline either asked from, and the newest of the person's completions is the one kept.
    #[test]
    fn the_persons_completion_answers_an_identical_operation() {
        let mut r = AnswerRecord::default();
        let asked = OperationAct::of(
            "windowproxy.viewportintersection\tp1\tw\tm\t-\tp1.1-0123456789abcdef",
        );
        let forced = OperationAct::of(
            "windowproxy.viewportintersection\td1\tv\tn\td1:0:2\td1.1-0123456789abcdef",
        );
        assert!(r.completion_for(&forced, Answerer::Tool).is_none());
        r.keep_completion(&asked, ".sMCAwIDEwIDEw");
        r.keep_completion(&asked, ".sMCA1MCAxMDAgNzA=");
        assert_eq!(
            r.completion_for(&forced, Answerer::Tool).as_deref(),
            Some(".sMCA1MCAxMDAgNzA=")
        );
        assert!(r.completion_for(&forced, Answerer::Record).is_some());
    }
}
