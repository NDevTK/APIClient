//! The visit as the person has it before them, where it is the one path: its clock goes no further than the person's own, so what they do
//! comes to the page as it is then, and a request without an answer had none by now. The path waits in one place for whatever comes first,
//! and a page that has nothing left to do keeps its world, since the person may do more to it.

use crate::explorer::{Explorer, Here, Waiting, Waits};
use crate::network::Given;
use crate::stand::Stand;
use renderer_page::{Changed, Pages, Window};
use std::collections::VecDeque;

/// What the person does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    /// The page's window has these sizes now.
    Window(Window),
}

#[derive(Default)]
pub(crate) struct Person {
    /// How many milliseconds since the page began have gone by for the person.
    clock: f64,
    /// The path while it waits, and when the page does something by itself, where that is known.
    asleep: Option<Waiting>,
    due: Option<f64>,
    /// What the person did that the page has not come to, with the moment of each.
    inputs: VecDeque<(f64, Input)>,
}

/// What comes to the page next.
#[derive(Clone, Copy)]
enum Next {
    Answer(Given),
    Input,
    /// The page's own timer or frame.
    Page,
}

impl Explorer<'_> {
    /// So much time has gone by for the person who has the visit before them, in milliseconds since the page began.
    pub fn clock(&mut self, at: f64) {
        if let Some(person) = &mut self.person {
            person.clock = person.clock.max(at);
            self.wakes();
        }
    }

    /// The person does this now, so many milliseconds after the page began.
    pub fn does(&mut self, at: f64, input: Input) {
        let person = self.person.as_mut();
        let person = person.expect("a person has the visit before them alone");
        person.inputs.push_back((at, input));
        self.clock(at);
    }

    /// Lets the visit look again at what comes next.
    pub(crate) fn wakes(&mut self) {
        let person = self.person.as_mut();
        if let Some(path) = person.and_then(|person| person.asleep.take()) {
            self.goes_on(path.into());
        }
    }

    /// The page can do nothing by itself before so many milliseconds pass, or before something comes. Whether the path goes on now.
    pub(crate) fn goes_on_alone(&mut self, here: &mut Here, passes: Option<f64>) -> bool {
        let now = self.since();
        let answer = self.next_answer(here);
        let person = self.person.as_mut().expect("the visit is alone");
        let start = self.pages.interpreter.start;
        let answer = answer.map(|given| (given.at - start, Next::Answer(given)));
        let input = person.inputs.front().map(|(at, _)| (*at, Next::Input));
        let page = passes.map(|passes| (now + passes, Next::Page));
        let all = [answer, input, page].into_iter().flatten();
        let all = all.map(|(at, next)| (at.max(now), next));
        let first = all.min_by(|a, b| a.0.total_cmp(&b.0));
        person.due = first.map(|(at, _)| at);
        let Some((at, next)) = first.filter(|(at, _)| *at <= person.clock) else {
            self.visit_at = person.due.map_or(person.clock, |due| due.min(person.clock));
            return false;
        };
        match next {
            Next::Page => {}
            Next::Answer(given) => self.give_answer(here, given),
            Next::Input => {
                let (_, input) = person.inputs.pop_front().expect("one was looked at");
                self.pages.pass(&mut self.world, at - now);
                match input {
                    Input::Window(window) => {
                        let changed = Changed::Window(window);
                        self.pages.changed(&mut self.world, &changed);
                    }
                }
            }
        }
        true
    }

    /// The visit rests until something comes.
    pub(crate) fn sleeps(&mut self, mut here: Here) {
        self.assumes(&mut here);
        here.way.printed = std::mem::take(&mut self.pages.interpreter.printed);
        self.pages.waits_again(&mut self.world);
        let person = self.person.as_ref().expect("the visit is alone");
        // It may go on for ever, and what it came to that is not built is said now.
        if person.due.is_none() || here.way.missed.is_some() {
            let thrown = Pages::thrown(&self.world);
            self.end(&here, thrown, here.way.requests.waits());
            here.way.missed = None;
        }
        let stand = Stand::at(self.leave(), here.way);
        let person = self.person.as_mut().expect("just seen");
        person.asleep = Some(Waiting::at(stand));
    }

    /// What the visit waits for behind a turn.
    pub(crate) fn person_waits(&self) -> Option<Waits> {
        let person = self.person.as_ref()?;
        let Some(path) = &person.asleep else {
            return Some(match self.outside.is_empty() {
                true if self.visit.is_none() => Waits::Nothing,
                true => Waits::New,
                false => Waits::Answers,
            });
        };
        Some(match person.due {
            Some(due) => Waits::Time(due),
            None if self.awaits_of(&path.stand.way.requests) => Waits::Answers,
            None => Waits::Nothing,
        })
    }
}
