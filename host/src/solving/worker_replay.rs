//! The requests of a SharedWorker that a solver has in the worlds of its paths, beside the page that made it (renderer/web/src/shared_worker.rs). On the
//! path of the visit it asks what the worker of the visit asked, which stands in a renderer of its own, and has those answers: nothing leaves a second
//! time. What the visit's did not ask is not sent, since what it does goes by all pages that it serves, and the solver has one of them.
//!
//! Residual. Not covered: a module of such a worker that is no script, which its page is taken to ask for. The next diff builds: the number of the worker at
//! each module that it imports. Absence shows as: a JSON module of a SharedWorker that a server is asked for twice.

use std::collections::{BTreeMap, BTreeSet};

use apiclient_messages::visit::Did;
use apiclient_messages::{Document, Request};
use apiclient_renderer::{Answer, Asked};

use super::replay::Replay;
use super::{PageId, Solving, Visited, Worker};

/// What a solver's page has of them.
#[derive(Default)]
pub struct Asks {
    /// Its requests that have no answer, each as `replay::summed` has it.
    pub waits: Vec<Asked>,
    /// Which worker each such document is.
    pub of: BTreeMap<Document, PageId>,
    /// The requests of each that it had the answers of.
    taken: BTreeSet<(PageId, usize)>,
    /// Those of which more than one thing comes, each with its number in the solver and how much that was told.
    told: BTreeMap<(PageId, usize), (Request, usize)>,
}

impl Asks {
    fn is_empty(&self) -> bool {
        self.waits.is_empty() && self.told.is_empty()
    }
}

/// A worker that is no more, for the solvers of the pages that it served.
pub struct Past {
    pub page: PageId,
    pub served: BTreeSet<PageId>,
    pub replay: Replay,
}

enum Found {
    At(PageId, usize),
    Waits,
    Nothing,
}

impl Solving {
    /// Gives the solvers what is known by now of these requests.
    pub fn answers_workers(&mut self) {
        let has_some = |(_, page): &(&PageId, &Visited)| !page.workers.is_empty();
        let pages = self.pages.iter().filter(has_some).map(|(id, _)| *id);
        for id in Vec::from_iter(pages) {
            let page = self.pages.get_mut(&id).expect("just seen");
            for asked in std::mem::take(&mut page.workers.waits) {
                self.answers_worker(id, asked);
            }
            self.tells_on(id);
        }
        let has_solver = |page: &PageId| self.pages.get(page).is_some_and(|of| of.solver.is_some());
        let past = &mut self.standing.past;
        past.retain(|of| of.served.iter().any(has_solver));
    }

    fn answers_worker(&mut self, id: PageId, asked: Asked) {
        let found = self.finds_worker(id, &asked);
        if let Found::At(of, place) = found
            && self
                .replay_of(of)
                .is_some_and(|of| !of.heard_at(place).is_empty())
        {
            let page = self.pages.get_mut(&id).expect("it asked");
            page.workers.taken.insert((of, place));
            page.workers.told.insert((of, place), (asked.request, 0));
            page.solver.iter_mut().for_each(|of| of.open -= 1);
            return;
        }
        let answer = match &found {
            Found::At(of, place) => match self.replay_of(*of).and_then(|of| of.answer_at(*place)) {
                Some(answer) => Some(answer.clone()),
                None if self.is_live(*of) => None,
                None => Some((Answer::Unsent, 0, None)),
            },
            Found::Waits => None,
            Found::Nothing => Some((Answer::Unsent, 0, None)),
        };
        let page = self.pages.get_mut(&id).expect("it asked");
        let Some((answer, took, namer)) = answer else {
            return page.workers.waits.push(asked);
        };
        let place = (false, asked.request.0);
        page.namers.extend(namer.map(|namer| (place, namer)));
        let document = page.answers(false, &asked, answer, took);
        if let Found::At(of, place) = found {
            page.workers.taken.insert((of, place));
            page.workers
                .of
                .extend(document.map(|document| (document, of)));
        }
    }

    /// Tells the solver what came meanwhile of those of which more comes.
    fn tells_on(&mut self, id: PageId) {
        let told = std::mem::take(&mut self.pages.get_mut(&id).expect("just seen").workers.told);
        let mut rest = BTreeMap::new();
        for ((of, place), (request, count)) in told {
            let Some(replay) = self.replay_of(of) else {
                continue;
            };
            let news = replay.heard_at(place)[count..].to_vec();
            let is_over = news.last().is_some_and(|(came, _)| came.is_last());
            let count = count + news.len();
            let page = self.pages.get_mut(&id).expect("just seen");
            if let Some(solver) = &mut page.solver {
                for (came, took) in news {
                    solver.hears(request, came, took);
                }
                if !is_over {
                    rest.insert((of, place), (request, count));
                }
            }
        }
        self.pages.get_mut(&id).expect("just seen").workers.told = rest;
    }

    fn finds_worker(&self, id: PageId, asked: &Asked) -> Found {
        let page = &self.pages[&id];
        let known = page.workers.of.get(&asked.document);
        let there = self.standing.there.iter();
        let there = there.filter(|of| of.served.contains(&id)).map(|of| of.page);
        let past = self.standing.past.iter();
        let past = past.filter(|of| of.served.contains(&id)).map(|of| of.page);
        let all = there.chain(past);
        let all = Vec::from_iter(all.filter(|of| known.is_none_or(|known| known == of)));
        let taken = &page.workers.taken;
        let find = |of: &PageId| {
            let place = self
                .replay_of(*of)?
                .place(asked, |place| !taken.contains(&(*of, place)))?;
            Some(Found::At(*of, place))
        };
        if let Some(found) = all.iter().find_map(find) {
            return found;
        }
        let is_busy = |of: &PageId| {
            let visit = self.pages.get(of).and_then(|of| of.visit.as_ref());
            visit.is_some_and(|visit| visit.is_busy() || visit.has_more())
        };
        // The visit may yet come to where the solver is, or its worker may.
        let comes = |page: &Visited| {
            let visit = page.visit.as_ref().filter(|visit| !Worker::is_over(visit));
            let mut acts = page.acts.iter();
            visit.is_some() && !page.replay.is_past(asked.at)
                || acts.any(|(_, _, did, _)| matches!(did, Did::Connects { .. }))
        };
        match all.iter().any(is_busy) || known.is_none() && comes(page) {
            true => Found::Waits,
            false => Found::Nothing,
        }
    }

    fn replay_of(&self, worker: PageId) -> Option<&Replay> {
        let mut past = self.standing.past.iter();
        let past = past.find(|of| of.page == worker).map(|of| &of.replay);
        past.or_else(|| Some(&self.pages.get(&worker)?.replay))
    }
}
