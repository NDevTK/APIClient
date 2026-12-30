//! The agents of one path: the page, which has the stack 0, and its dedicated workers (`renderer_web::worker`), each with a stack and a clock
//! of its own.
//!
//! Those that can go on have turns by the work that they did, the least first, and one ends with its task or with [`SLICE`]. An agent that
//! has nothing due has its clock pass to what is due next, the first of all agents' first, so no message comes from a moment that its receiver
//! has behind it. The clock of one that computes stands, and the others' pass by it no further than its work is worth in time ([`RATE`]), or
//! for a page that a person has before them than time has gone by outside. So a worker that never ends stops no timer of its page, and a page
//! that waits a while for its worker's answer does not give it up at once.
//!
//! All of this follows from what lies in the world, and never from the quantum that a turn of the path has.

use super::{Page, Pages, Rest};
use renderer_base::Work;
use renderer_heap::{Mem, Ref, Value, World};
use renderer_js::builtins::atomics;
use renderer_js::interpret;
use renderer_js::machine::{self, operands};
use renderer_js::unknown::Path;
use renderer_web::exchange;
use renderer_web::member::web;
use renderer_web::request::{self, Request};
use renderer_web::tasks;
use renderer_web::worker::{self, Worker};

/// The work that an agent has at once while another can go on: docs/scheduler-policy.md.
const SLICE: f64 = 50_000.0;

/// How much work is taken for a millisecond where an agent computes while the clock of another passes: docs/scheduler-policy.md.
const RATE: f64 = 100_000.0;

/// Whether a script stands still for this request.
fn waits_for(mem: &Mem, r: Ref<Request>) -> bool {
    r.some().is_some_and(|r| mem.get(r).answer == Value::HOLE)
}

impl Pages<'_> {
    /// The worker that has the stack of this number.
    pub(super) fn worker(world: &World, agent: u32) -> Ref<Worker> {
        worker::of_number(&world.mem, Self::realm(world), agent)
    }

    /// Whether the page has workers. Those that ended are let go here, with what stood on their stacks.
    pub fn has_workers(&mut self, world: &mut World) -> bool {
        self.interpreter.stand(&world.mem, Self::own_path(world));
        let all = worker::all(&self.interpreter, &world.mem);
        let is_ended = |world: &World, r: Ref<Worker>| world.mem.get(r).is_ended();
        for r in all
            .iter()
            .filter(|r| is_ended(world, **r))
            .copied()
            .collect::<Vec<_>>()
        {
            let number = world.mem.get(r).number;
            world.stack.turn_to(&mut world.mem, number);
            while world.stack.size() > 0 {
                world.stack.pop(&world.mem);
            }
            world.stack.turn_to(&mut world.mem, 0);
            worker::is_gone(&self.interpreter, &mut world.mem, r);
        }
        all.iter().any(|r| !is_ended(world, *r))
    }

    /// Whether the page itself has nothing on its stack while a worker computes.
    pub fn is_idle(world: &World) -> bool {
        world.stack.agent() == 0 && world.stack.size() == 0
    }

    /// The clock of the agent that asked for the request `id`, with its jobs.
    pub(super) fn path_of(&self, world: &World, id: u32) -> Ref<Path> {
        // That of its document is the page's own.
        if id == 0 {
            return Self::own_path(world);
        }
        let realm = request::realm_of(&world.mem, Self::realm(world), id);
        let worker = worker::of_realm(&world.mem, realm);
        worker.map_or(Self::own_path(world), |r| world.mem.get(r).path)
    }

    /// What that clock shows.
    pub fn time_of(&self, world: &World, id: u32) -> f64 {
        world.mem.get(self.path_of(world, id)).time
    }

    /// It passes to this moment, if it is not past it.
    pub fn passes_to(&self, world: &mut World, id: u32, at: f64) {
        let path = self.path_of(world, id);
        let of = world.mem.edit(path);
        of.time = of.time.max(at);
    }

    /// How much work the agent did, and how much it had done as its task began.
    fn work_of(world: &World, agent: u32) -> [f64; 2] {
        match agent {
            0 => {
                let page = world.mem.get(world.anchor::<Page>());
                [page.work, page.began_at]
            }
            agent => {
                let of = world.mem.get(Self::worker(world, agent));
                [of.work, of.began]
            }
        }
    }

    fn set_work(world: &mut World, agent: u32, [work, began]: [f64; 2]) {
        match agent {
            0 => {
                let page = world.mem.edit(world.anchor::<Page>());
                (page.work, page.began_at) = (work, began);
            }
            agent => {
                let r = Self::worker(world, agent);
                let of = world.mem.edit(r);
                (of.work, of.began) = (work, began);
            }
        }
    }

    /// The numbers of the agents, that which did the least work first.
    fn in_turn(&self, world: &World) -> Vec<u32> {
        let workers = worker::all(&self.interpreter, &world.mem).into_iter();
        let numbers = workers.map(|r| world.mem.get(r).number).chain([0]);
        let mut all: Vec<_> = numbers
            .map(|agent| (Self::work_of(world, agent)[0], agent))
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        all.into_iter().map(|(_, agent)| agent).collect()
    }

    fn goes_to(&mut self, world: &mut World, agent: u32) {
        world.stack.turn_to(&mut world.mem, agent);
        self.interpreter.stand(&world.mem, Self::path(world));
        debug_assert!(
            agent == 0 || self.interpreter.realm == world.mem.get(Self::worker(world, agent)).realm,
            "a worker was left standing in another realm than its own"
        );
    }

    /// Whether a script of the agent is on its stack and does not stand still.
    fn computes(world: &World, agent: u32) -> bool {
        let mem = &world.mem;
        let stands = match agent {
            0 => waits_for(mem, mem.get(world.anchor::<Page>()).pauses),
            agent => {
                let of = mem.get(Self::worker(world, agent));
                let waits = of.waits.some().is_some_and(|r| !atomics::is_over(mem, r));
                waits || waits_for(mem, of.pauses)
            }
        };
        world.stack.size_of(mem, agent) > 0 && !stands
    }

    /// Until when the clock of this agent may pass while others compute, or none where none does.
    fn reach(&self, world: &World, all: &[u32], agent: u32) -> Option<f64> {
        let others = all.iter().copied().filter(|other| *other != agent);
        let others = others.filter(|other| Self::computes(world, *other));
        let moments = others.map(|other| {
            let [work, began] = Self::work_of(world, other);
            let path = match other {
                0 => Self::own_path(world),
                other => world.mem.get(Self::worker(world, other)).path,
            };
            world.mem.get(path).time + (work - began) / RATE
        });
        let first = moments.min_by(f64::total_cmp)?;
        Some(self.now.unwrap_or(first))
    }

    /// The agent whose turn it is goes on, or that which did the least work and can.
    pub(super) fn turns(&mut self, world: &mut World, work: &mut Work) -> Option<Rest> {
        let page = world.anchor::<Page>();
        let now = world.stack.agent();
        let until = world.mem.get(page).until;
        if Self::computes(world, now) && Self::work_of(world, now)[0] < until {
            return self.has_turn(world, work);
        }
        let all = self.in_turn(world);
        // Those that do nothing now, each with the moment of its clock when it goes on by itself.
        let mut idle: Vec<(Option<f64>, u32)> = Vec::new();
        let mut wants = false;
        for agent in all.iter().copied() {
            let reach = self.reach(world, &all, agent);
            if Self::computes(world, agent) {
                let is_idle = idle.iter().any(|(_, agent)| *agent == 0);
                let waits = is_idle || !idle.is_empty() && self.open_requests(world) > 0;
                if waits && world.mem.get(page).turned == 0 {
                    let reach = self.reach(world, &all, u32::MAX);
                    world.mem.edit(page).turned = 1;
                    if is_idle {
                        self.goes_to(world, 0);
                    }
                    return Some(Rest::Turn(reach.expect("this one computes")));
                }
                self.goes_to(world, agent);
                let of = world.mem.edit(page);
                (of.turned, of.until) = (0, f64::INFINITY);
                let until = Self::work_of(world, agent)[0] + SLICE;
                world.mem.edit(page).until = until;
                return self.has_turn(world, work);
            }
            self.limit = reach.unwrap_or(f64::NEG_INFINITY);
            self.goes_to(world, agent);
            match self.takes_up(world, &all, work) {
                // The text of its document is the page's alone.
                Some(Rest::Waits { requests, time }) => {
                    wants |= requests > self.open_requests(world);
                    let clock = world.mem.get(Self::path(world)).time;
                    idle.push((time.map(|time| clock + time), agent));
                }
                Some(Rest::Done) => idle.push((None, agent)),
                rest => return rest,
            }
        }
        let dues = idle
            .iter()
            .filter_map(|(due, agent)| Some(((*due)?, *agent)));
        let first = dues.min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let (due, agent) = match first {
            Some((due, agent)) => (Some(due), agent),
            None => (None, 0),
        };
        self.goes_to(world, agent);
        if due.is_some() && world.mem.get(page).waited != 0 {
            self.limit = f64::INFINITY;
            return self.takes_up(world, &all, work);
        }
        let requests = self.open_requests(world) + u32::from(wants);
        if due.is_none() && requests == 0 {
            return Some(Rest::Done);
        }
        let clock = world.mem.get(Self::path(world)).time;
        Some(Rest::Waits {
            requests,
            time: due.map(|due| (due - clock).max(0.0)),
        })
    }

    /// The agent that the world stands on begins what is next for it, or says why it does not. One that did nothing for a while has no turns to
    /// make up for.
    fn takes_up(&mut self, world: &mut World, all: &[u32], work: &mut Work) -> Option<Rest> {
        let agent = world.stack.agent();
        let others = all.iter().filter(|other| Self::computes(world, **other));
        let least = others.map(|other| Self::work_of(world, *other)[0]);
        let least = least.min_by(f64::total_cmp).unwrap_or(0.0);
        let own = Self::work_of(world, agent)[0].max(least);
        let was = Self::work_of(world, agent);
        Self::set_work(world, agent, [own; 2]);
        world.mem.edit(world.anchor::<Page>()).until = own + SLICE;
        let rest = self.has_turn(world, work);
        if matches!(rest, Some(Rest::Waits { .. } | Rest::Done)) {
            Self::set_work(world, agent, was);
        }
        rest
    }

    /// The agent that the world stands on goes on, no further than its turn.
    fn has_turn(&mut self, world: &mut World, work: &mut Work) -> Option<Rest> {
        let agent = world.stack.agent();
        let until = world.mem.get(world.anchor::<Page>()).until;
        let left = (until - Self::work_of(world, agent)[0]).clamp(1.0, SLICE);
        let mut part = work.part(left as u32);
        let rest = match agent {
            0 => self.goes_on(world, &mut part),
            _ => self.worker_goes_on(world, &mut part),
        };
        let [did, began] = Self::work_of(world, agent);
        Self::set_work(world, agent, [did + part.charged() as f64, began]);
        work.takes(&part);
        match rest {
            Some(Rest::Quantum | Rest::Script(interpret::Rest::Quantum)) if !work.is_done() => None,
            rest => rest,
        }
    }

    /// The same of a worker, whose tasks have their jobs behind them.
    fn worker_goes_on(&mut self, world: &mut World, work: &mut Work) -> Option<Rest> {
        let r = Self::worker(world, world.stack.agent());
        let of = world.mem.get(r);
        let (path, pauses) = (of.path, of.pauses);
        let requests = self.open_requests(world);
        if waits_for(&world.mem, pauses) {
            let time = None;
            return Some(Rest::Waits { requests, time });
        }
        if !pauses.is_none() {
            world.mem.edit(r).pauses = Ref::NONE;
            machine::answer(&mut world.stack, Value::UNDEFINED);
        }
        if let Some(waiter) = world.mem.get(r).waits.some() {
            let clock = world.mem.get(path).time;
            let by = world.mem.get(waiter).by;
            if !atomics::is_over(&world.mem, waiter) {
                if by > clock && by > self.limit || by == f64::INFINITY {
                    let time = by.is_finite().then_some(by - clock);
                    return Some(Rest::Waits { requests, time });
                }
                atomics::gives_up(&mut world.mem, waiter);
                world.mem.edit(world.anchor::<Page>()).waited = 0;
            }
            // It goes on no sooner than it was woken.
            world.mem.edit(path).time = clock.max(by);
            world.mem.edit(r).waits = Ref::NONE;
            machine::answer(&mut world.stack, Value::UNDEFINED);
        }
        if world.stack.size() == 0 {
            tasks::catches_up(&self.interpreter, &mut world.mem);
            let clock = world.mem.get(path).time;
            let Some(due) = worker::due(&self.interpreter, &mut world.mem, r) else {
                return Some(match requests {
                    0 => Rest::Done,
                    requests => Rest::Waits {
                        requests,
                        time: None,
                    },
                });
            };
            if due > clock && due > self.limit {
                let time = Some(due - clock);
                return Some(Rest::Waits { requests, time });
            }
            let next = worker::next(&self.interpreter, &mut world.mem, r);
            let (machine, given) = next.expect("a task is due");
            world.mem.edit(r).runs = 1;
            let of = world.mem.edit(world.anchor::<Page>());
            of.waited = 0;
            of.begun += 1;
            let World { mem, stack, .. } = world;
            self.interpreter.begin(mem, stack, path, machine, &given);
            return None;
        }
        let page = world.anchor::<Page>();
        let World { mem, stack, .. } = world;
        match self.interpreter.run(mem, stack, path, work) {
            interpret::Rest::Done(_) if mem.get(r).runs != 0 => {
                mem.edit(r).runs = 0;
                mem.edit(page).begun += 1;
                let checkpoint = web(self.store).checkpoint;
                self.interpreter
                    .begin(mem, stack, path, checkpoint, &operands([]));
                None
            }
            interpret::Rest::Done(_) => {
                mem.edit(page).begun += 1;
                if mem.get(r).closes() {
                    worker::ends(&mut self.interpreter, mem, r);
                }
                None
            }
            interpret::Rest::Thrown(error) => {
                unreachable!("what a task throws is reported: {error:?}")
            }
            interpret::Rest::Host { call, value, .. } => {
                if let Some(request) = exchange::paused(self.store, call, value) {
                    mem.edit(r).pauses = request;
                    mem.edit(page).begun += 1;
                } else if let Some(waiter) = atomics::waits(self.store, call, value) {
                    mem.edit(r).waits = waiter;
                    mem.edit(page).begun += 1;
                } else {
                    machine::answer(stack, Value::UNDEFINED);
                }
                None
            }
            rest => Some(Rest::Script(rest)),
        }
    }

    /// `Pages::abandon` of a worker, whose stack is empty.
    pub(super) fn abandons(world: &mut World) {
        let r = Self::worker(world, world.stack.agent());
        if let Some(waiter) = world.mem.get(r).waits.some() {
            atomics::gives_up(&mut world.mem, waiter);
        }
        let of = world.mem.edit(r);
        (of.runs, of.pauses, of.waits) = (0, Ref::NONE, Ref::NONE);
    }
}
