//! What a page does to its service workers and what who runs it says of them, in every order that the two may come in.

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret;
use renderer_page::service_workers::does::{Error, State, Worker};
use renderer_page::service_workers::{Change, Does, Done, Registration};
use renderer_page::{Answer, Changed, Own, Pages, Rest, Visit};

fn registration(state: State) -> Registration {
    let worker = Worker {
        number: 2,
        address: "https://a.test/sw.js".to_owned(),
        state,
    };
    let mut workers = [None, None, None];
    workers[match state {
        State::Installing => 0,
        State::Installed => 1,
        _ => 2,
    }] = Some(worker);
    Registration {
        number: 1,
        scope: "https://a.test/".to_owned(),
        via_cache: 0,
        workers,
        preloads: false,
        preload: "true".to_owned(),
    }
}

/// What who runs the page says next.
enum Says {
    /// What came of the oldest that it asked for.
    Answers(Done),
    Tells(Change),
}

/// Runs the script at `https://a.test/`, with these said one after the other each time that it waits. What it did and printed.
fn run(script: &str, says: Vec<Vec<Says>>) -> (Vec<Does>, Vec<String>) {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    let mut world = World::new(&renderer_page::heap(1 << 30));
    let sources = [("location.href", "https://a.test/")];
    let visit = Visit {
        is_plain: true,
        ..Visit::of(&sources)
    };
    pages.open(&mut world, &visit);
    let markup = format!(
        "<script>(async () => {{ {script} }})().catch(e => print(e.name, e.message))</script>"
    );
    let parser = Pages::parser(&world);
    let markup = Value::name(store.name(&markup).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
    let (mut does, mut open) = (Vec::new(), Vec::new());
    let mut says = says.into_iter();
    loop {
        match pages.run(&mut world, &mut Work::new(1 << 20)) {
            Rest::Ask(asked) => {
                let sent = pages.sent(&world, asked);
                let Some(Own::Workers(asks)) = sent.own else {
                    panic!("it asks for nothing else");
                };
                does.push(asks);
                open.push(asked.id);
            }
            Rest::Waits { .. } | Rest::Done => {
                let Some(now) = says.next() else {
                    break;
                };
                for says in now {
                    match says {
                        Says::Answers(done) => {
                            let answer = Answer::Served(done);
                            pages.answer(&mut world, open.remove(0), 1, answer);
                        }
                        Says::Tells(change) => {
                            let change = Changed::Workers {
                                window: 0,
                                change: &change,
                            };
                            pages.changed(&mut world, &change);
                            pages.waits_again(&mut world);
                        }
                    }
                }
            }
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built");
            }
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built");
            }
            Rest::Quantum | Rest::Script(interpret::Rest::Quantum) => {}
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            rest => panic!("{rest:?}"),
        }
    }
    assert_eq!(pages.threw(), [""; 0]);
    (does, std::mem::take(&mut pages.interpreter.printed))
}

const REGISTERS: &str = "const c = navigator.serviceWorker; c.oncontrollerchange = () => print('controls', c.controller.state);
    c.ready.then((r) => print('ready', r.active.state));
    const r = await c.register('/sw.js'); print('registered', r.scope, r.installing?.state); r.onupdatefound = () => print('updatefound');
    const w = r.installing; w.onstatechange = () => print(w.state, r.installing === w, r.waiting === w, r.active === w);";

const PRINTS: [&str; 7] = [
    "registered https://a.test/ installing",
    "updatefound",
    "installed false true false",
    "activating false false true",
    "ready activating",
    "controls activating",
    "activated false false true",
];

/// The rest of its life behind that.
fn lives() -> Vec<Says> {
    let is = |state| Says::Tells(Change::Is(registration(state)));
    let state = |state| Says::Tells(Change::State(2, state));
    vec![
        is(State::Installed),
        state(State::Installed),
        is(State::Activating),
        state(State::Activating),
        Says::Tells(Change::Claims(registration(State::Activating), 0)),
        state(State::Activated),
    ]
}

/// What is told and what is answered have each their own way to the page, so any of them may be there first.
#[test]
fn a_page_hears_of_its_worker_in_the_order_of_chrome() {
    let is = || Says::Tells(Change::Is(registration(State::Installing)));
    let has = || Says::Answers(Done::Has(1, 7));
    let behind = || Says::Tells(Change::Answered(7));
    let finds = || Says::Tells(Change::Finds(1));
    let none = || Says::Answers(Done::Found(Vec::new()));
    for (which, first) in [
        vec![vec![is(), has(), behind(), finds()]],
        vec![vec![is(), behind(), finds(), has()]],
        vec![vec![has(), is(), behind(), finds()]],
        vec![vec![is(), behind(), finds()], vec![has()]],
        vec![vec![has()], vec![is(), behind(), finds()]],
    ]
    .into_iter()
    .enumerate()
    {
        let says = [vec![vec![none()]], first, vec![lives()]].concat_all();
        let (does, printed) = run(REGISTERS, says);
        assert_eq!(does.len(), 2, "{does:?}");
        assert_eq!(printed, PRINTS, "{which}");
    }
}

trait Together<T> {
    fn concat_all(self) -> Vec<T>;
}

impl<T, const N: usize> Together<T> for [Vec<T>; N] {
    fn concat_all(self) -> Vec<T> {
        self.into_iter().flatten().collect()
    }
}

/// What it asks which there are may have been said before a change that it is told of first.
#[test]
fn a_page_asks_again_where_something_changed_meanwhile() {
    let script = "const all = await navigator.serviceWorker.getRegistrations(); print(all.length, all[0]?.active.state);";
    let is = Says::Tells(Change::Is(registration(State::Activated)));
    let found = || Done::Found(vec![registration(State::Activated)]);
    let says = vec![
        vec![is, Says::Answers(Done::Found(Vec::new()))],
        vec![Says::Answers(found())],
    ];
    let (does, printed) = run(script, says);
    assert_eq!(does, [Does::Finds, Does::Finds]);
    assert_eq!(printed, ["1 activated"]);
}

/// A path that nobody has a worker for goes on as one of whom the worker is there.
#[test]
fn a_path_of_its_own_has_a_worker_that_comes_to_be_active() {
    let says = vec![
        vec![Says::Answers(Done::Found(Vec::new()))],
        vec![Says::Answers(Done::Apart)],
    ];
    let (_, printed) = run(REGISTERS, says);
    let rest = PRINTS.into_iter().filter(|of| !of.starts_with("controls"));
    assert_eq!(printed, Vec::from_iter(rest));
}

#[test]
fn what_fails_has_the_words_that_came() {
    let fails = Done::Fails(Error::Security, "no".to_owned());
    let says = vec![
        vec![Says::Answers(Done::Found(Vec::new()))],
        vec![Says::Answers(fails)],
    ];
    let (does, printed) = run(
        "await navigator.serviceWorker.register('/a/sw.js#x', { type: 'module' });",
        says,
    );
    let registers = Does::Registers {
        address: "https://a.test/a/sw.js".to_owned(),
        scope: "https://a.test/a/".to_owned(),
        is_module: true,
        via_cache: 0,
    };
    assert_eq!(does, [Does::Finds, registers]);
    assert_eq!(printed, ["SecurityError no"]);
}
