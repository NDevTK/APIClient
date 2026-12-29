use super::*;
use crate::document_place::DocumentPlace;
use crate::fetch::origin_of_url;
use crate::solving::PageId;
use apiclient_messages::caches::{Head, Header, Kind};
use apiclient_messages::routes::{Condition, Is, Pattern};
use apiclient_messages::visit::NavigationType;
use apiclient_messages::{Cache, Credentials, Document, Mode, Policy, Redirect};
use url::Url;

const KEY: &str = "https://a.test";
const SW: &str = "https://a.test/sw.js";
const ALL: Handles = Handles {
    install: true,
    activate: true,
    fetch: true,
    is_empty: false,
    message: true,
};

fn document(address: &str) -> DocumentRecord {
    let url = Url::parse(address, None).expect("an address");
    DocumentRecord {
        place: DocumentPlace::new(address.to_owned(), origin_of_url(&url)),
        ..crate::solving::a_document()
    }
}

fn root(page: u64) -> Root {
    (PageId::for_test(page), Document(1))
}

fn script(address: &str, body: &str) -> Script {
    let kind = Header {
        name: Str::cut("Content-Type"),
        value: Bytes::new(&b"text/javascript; charset=utf-8"[..]).unwrap(),
    };
    Script {
        address: address.to_owned(),
        head: Head {
            kind: Kind::Basic,
            address: Str::cut(address),
            redirected: false,
            status: 200,
            status_text: Bytes::new(&b"OK"[..]).unwrap(),
            headers: List::new(vec![kind]).unwrap(),
        },
        body: body.as_bytes().to_vec(),
    }
}

/// The registrations of one key, and what was asked of them last.
struct Case {
    all: ServiceWorkers,
    last: u64,
}

impl Case {
    fn new() -> Case {
        let mut all = ServiceWorkers::default();
        all.is_known(KEY, None);
        Case { all, last: 0 }
    }

    fn acts(&mut self) -> Vec<Act> {
        std::iter::from_fn(|| self.all.next_act()).collect()
    }

    fn asks(&mut self, does: Does, worker: Option<&At>) -> u64 {
        self.last += 1;
        let by = By {
            key: KEY,
            document: &document("https://a.test/p"),
            worker,
        };
        self.all.asks(self.last, &by, does);
        self.last
    }

    fn registers(&mut self, scope: &str) -> u64 {
        self.asks(registers(SW, scope), None)
    }

    /// Answers what a job asks for, each by its address, and gives the acts behind that.
    fn gives(&mut self, scripts: &[(&str, &str)]) -> Vec<Act> {
        let mut acts = Vec::new();
        loop {
            let (asks, rest): (Vec<Act>, Vec<Act>) =
                (self.acts().into_iter()).partition(|act| matches!(act, Act::Asks(_)));
            acts.extend(rest);
            if asks.is_empty() {
                return acts;
            }
            for act in asks {
                let Act::Asks(asks) = act else { unreachable!() };
                let mut all = scripts.iter();
                let body = all.find(|(address, _)| *address == asks.address);
                let body = body.map(|(address, body)| script(address, body));
                self.all.came(&asks, body.ok_or(Fault::Status(404)), false);
            }
        }
    }

    /// Has the first worker of the scope be active.
    fn is_active(&mut self, scope: &str) -> At {
        self.registers(scope);
        let at = begun(&self.gives(&[(SW, "1")]));
        self.is_installed(&at);
        at
    }

    /// Runs a new worker to its activation.
    fn is_installed(&mut self, at: &At) {
        self.runs(at, ALL);
        self.is_over(at, true);
        self.is_over(at, true);
        self.acts();
    }

    fn runs(&mut self, at: &At, handles: Handles) {
        let is_good = true;
        self.all.says(at, &Says::Runs { is_good, handles });
    }

    /// The first event that the worker has is over.
    fn is_over(&mut self, at: &At, is_good: bool) {
        let run = self.all.version(at).and_then(|of| of.run.as_ref());
        let first = run.and_then(|run| run.events.keys().next().copied());
        if let Some(number) = first {
            self.all.says(at, &Says::Ends { number, is_good });
        }
    }

    fn states(&self) -> [Option<(u32, State)>; 3] {
        let of = &self.all.keys[KEY].all[0];
        [&of.installing, &of.waiting, &of.active]
            .map(|of| of.as_ref().map(|of| (of.number, of.state)))
    }
}

fn registers(address: &str, scope: &str) -> Does {
    Does::Registers {
        address: Str::cut(address),
        scope: Str::cut(scope),
        is_module: false,
        via_cache: ViaCache::Imports,
    }
}

fn begun(acts: &[Act]) -> At {
    let mut acts = acts.iter();
    let found = acts.find_map(|act| match act {
        Act::Begins(at) => Some(at.clone()),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("no worker begins"))
}

fn answer(acts: &[Act], number: u64) -> Option<Done> {
    let mut acts = acts.iter();
    acts.find_map(|act| match act {
        Act::Answers(of, done) if *of == number => Some(done.clone()),
        _ => None,
    })
}

fn why(acts: &[Act], number: u64) -> (Error, String) {
    match answer(acts, number) {
        Some(Done::Fails { error, why }) => {
            let why = why.split("'): ").nth(1).unwrap_or(&why).to_owned();
            (error, why)
        }
        done => panic!("{done:?}"),
    }
}

/// What the documents are told, in short.
fn told(acts: &[Act]) -> Vec<String> {
    let said = acts.iter().filter_map(|act| match act {
        Act::Tells(_, Change::Is { registration: of }) => {
            let worker = |of: &Option<Worker>| of.as_ref().map_or(0, |of| of.number);
            let all = [&of.installing, &of.waiting, &of.active].map(worker);
            Some(format!("is {all:?}"))
        }
        Act::Tells(_, Change::State { worker, state }) => Some(format!("{worker} {state:?}")),
        Act::Tells(_, Change::Finds { .. }) => Some("finds".to_owned()),
        Act::Tells(_, Change::Goes { .. }) => Some("goes".to_owned()),
        Act::Tells(_, Change::Serves { .. }) => Some("serves".to_owned()),
        Act::Tells(_, change) => unreachable!("the session tells one page of {change:?}"),
        Act::Claims(..) => Some("claims".to_owned()),
        Act::Answers(..) => Some("answers".to_owned()),
        Act::Begins(at) => Some(format!("begins {}", at.worker)),
        Act::Ends(at) => Some(format!("ends {}", at.worker)),
        Act::Sends(at, event) => {
            let what = match event {
                Event::Installs { .. } => "installs",
                Event::Activates { .. } => "activates",
                Event::Fetches { .. } => "fetches",
                Event::Takes { .. } => "takes",
                Event::Drops { .. } => "drops",
            };
            Some(format!("{} {what}", at.worker))
        }
        Act::Routes(_, source) => Some(format!("route {source:?}")),
        Act::Looks(_, _, name) => Some(format!("looks {name:?}")),
        Act::GoesOn(_) => Some("goes on".to_owned()),
        Act::Fails(_) => Some("fails".to_owned()),
        Act::Again(_) => Some("again".to_owned()),
        Act::Asks(_) | Act::Keeps(_) => None,
    });
    said.collect()
}

fn asked(address: &str) -> Asked {
    Asked {
        method: Str::cut("GET"),
        address: Str::cut(address),
        headers: List::new(Vec::new()).unwrap(),
        body: None,
        destination: Str::cut(""),
        mode: Mode::Cors,
        credentials: Credentials::SameOrigin,
        cache: Cache::Default,
        redirect: Redirect::Follow,
        referrer: Str::cut(""),
        policy: Policy::Unstated,
        integrity: Str::cut(""),
        keepalive: false,
        goes: NavigationType::Navigates,
    }
}

fn fetch(number: u64) -> Fetch {
    Fetch {
        fetch: FetchId::for_test(number),
        asked: asked("https://a.test/x"),
        client: String::new(),
        resulting: String::new(),
        is_raced: false,
    }
}

/// The route of this path, or of each request where that is empty, for a worker that runs, or does not.
fn route(path: &str, runs: Option<bool>, source: Source) -> Route {
    let any = || Str::cut("*");
    let pattern = (!path.is_empty()).then(|| Pattern {
        protocol: any(),
        username: any(),
        password: any(),
        hostname: any(),
        port: any(),
        pathname: Str::cut(path),
        search: any(),
        hash: any(),
        ignores_case: false,
    });
    let is = Is {
        pattern,
        method: None,
        mode: None,
        destination: None,
        runs,
    };
    let is = Condition::Is { is: Box::new(is) };
    Route {
        condition: List::new(vec![is]).unwrap(),
        source,
    }
}

fn from(kind: timing::Source) -> Source {
    Source::Is { kind }
}

/// Of the routes of a worker the first that a request is for says who answers it, before the worker is asked, and the next session has them too. They are
/// stated while it is installed, and by itself alone.
#[test]
fn a_request_goes_by_the_first_route_that_it_is_for() {
    use timing::Source as Kind;
    let mut case = Case::new();
    case.registers("https://a.test/");
    let at = begun(&case.gives(&[(SW, "1")]));
    case.runs(&at, ALL);
    case.acts();
    let named = Source::Cache {
        name: Str::cut("b"),
    };
    let both = [Condition::Or { count: 2 }, Condition::Not];
    let mut other = route("/net/*", None, from(Kind::Cache));
    let parts = [route("/a/*", None, from(Kind::Cache)), other.clone()];
    let parts = parts.iter().flat_map(|of| of.condition.to_vec());
    other.condition = List::new(parts.chain(both).collect()).unwrap();
    let all = vec![
        route("/net/*", None, from(Kind::Network)),
        route("/a/*", Some(false), from(Kind::Network)),
        route("/a/b", None, named),
        route("/a/*", None, from(Kind::FetchEvent)),
        other,
    ];
    let routes = |all: Vec<Route>| Does::Routes {
        routes: List::new(all).unwrap(),
    };
    let number = case.asks(routes(all), Some(&at));
    assert_eq!(answer(&case.acts(), number), Some(Done::Did { is: true }));
    let more = |count| vec![route("", None, from(Kind::Race)); count];
    let number = case.asks(routes(more(251)), Some(&at));
    let too_many = (Error::Type, "Too many router rules.");
    let (error, said) = why(&case.acts(), number);
    assert_eq!((error, said.ends_with(too_many.1)), (too_many.0, true));
    case.is_over(&at, true);
    case.is_over(&at, true);
    case.acts();
    let number = case.asks(routes(more(1)), Some(&at));
    assert_eq!(why(&case.acts(), number).0, Error::InvalidState);
    let went = |all: &mut ServiceWorkers, path: &str| {
        let id = FetchId::for_test(1);
        let address = format!("https://a.test{path}");
        assert!(all.reserves((KEY, &address), (id, false)));
        let fetch = Fetch {
            asked: asked(&address),
            ..fetch(1)
        };
        all.fetches(Client::Comes(id), fetch);
        let acts: Vec<Act> = std::iter::from_fn(|| all.next_act()).collect();
        told(&acts).join(", ")
    };
    let expected = |a: &'static str| {
        [
            ("/net/x", "route Some(Network), goes on"),
            ("/a/b", a),
            ("/b", "route Some(Cache), looks None"),
        ]
    };
    for (path, went_to) in expected("route Some(Cache), looks Some(\"b\")") {
        assert_eq!(went(&mut case.all, path), went_to, "{path}");
    }
    let of = went(&mut case.all, "/a/c");
    assert_eq!(of, format!("route Some(FetchEvent), {} fetches", at.worker));
    let kept = case.all.kept(KEY).expect("one is active");
    let mut next = ServiceWorkers::default();
    next.is_known(KEY, Some(&kept));
    // Its worker does not run yet.
    for (path, went_to) in expected("route Some(Network), goes on") {
        assert_eq!(went(&mut next, path), went_to, "{path}");
    }
}

/// A route that needs a listener is none of a worker without one, and a condition that no renderer of ours says is refused.
#[test]
fn a_route_that_cannot_be_is_refused() {
    use timing::Source as Kind;
    let mut routes = Routes::default();
    for kind in [Kind::FetchEvent, Kind::Race] {
        assert!(
            routes
                .adds(vec![route("", None, from(kind))], false)
                .is_err()
        );
    }
    for parts in [
        vec![],
        vec![Condition::Not],
        vec![Condition::Or { count: 1 }],
        vec![Condition::Or { count: 0 }, Condition::Or { count: 0 }],
    ] {
        let of = Route {
            condition: List::new(parts).unwrap(),
            source: from(Kind::Network),
        };
        assert!(routes.adds(vec![of], true).is_err());
    }
    assert!(routes.is_empty());
    let of = route("/(a)", None, from(Kind::Network));
    assert!(routes.adds(vec![of], true).is_err());
}

/// The order is that of Chrome 159: `updatefound` behind the promise, and the state behind the registration.
#[test]
fn a_worker_is_installed_and_then_active() {
    let mut case = Case::new();
    let number = case.registers("https://a.test/");
    let acts = case.gives(&[(SW, "1")]);
    let at = begun(&acts);
    assert_eq!(told(&acts), ["begins 2"]);
    assert_eq!(case.states(), [None, None, None]);
    case.runs(&at, ALL);
    let acts = case.acts();
    assert_eq!(
        told(&acts),
        [
            "is [2, 0, 0]",
            "2 Installing",
            "answers",
            "finds",
            "2 installs"
        ]
    );
    assert_eq!(
        answer(&acts, number),
        Some(Done::Has {
            registration: 1,
            answer: 0
        })
    );
    case.is_over(&at, true);
    let acts = told(&case.acts());
    let expected = [
        "is [0, 2, 0]",
        "2 Installed",
        "is [0, 0, 2]",
        "2 Activating",
        "serves",
        "2 activates",
    ];
    assert_eq!(acts, expected);
    case.is_over(&at, false);
    assert_eq!(told(&case.acts()), ["2 Activated"]);
    // The same once more is the same registration.
    let again = case.registers("https://a.test/");
    assert_eq!(
        answer(&case.acts(), again),
        Some(Done::Has {
            registration: 1,
            answer: 0
        })
    );
}

#[test]
fn a_worker_that_is_none_leaves_no_registration() {
    let other = Some("https://a.test/sub/");
    let cases = [
        (
            None,
            None,
            Error::Type,
            "A bad HTTP response code (404) was",
        ),
        (
            Some("1"),
            other,
            Error::Security,
            "The path of the provided",
        ),
    ];
    for (body, script, error, begins) in cases {
        let mut case = Case::new();
        let address = script.map_or(SW.to_owned(), |of| format!("{of}sw.js"));
        let number = case.asks(registers(&address, "https://a.test/"), None);
        let scripts: Vec<(&str, &str)> = body.map(|of| (&address[..], of)).into_iter().collect();
        let (is, why) = why(&case.gives(&scripts), number);
        assert_eq!(is, error);
        assert!(why.starts_with(begins), "{why}");
        assert!(case.all.keys[KEY].all.is_empty());
    }
    let mut case = Case::new();
    let number = case.registers("https://a.test/");
    let at = begun(&case.gives(&[(SW, "throw 1")]));
    let handles = ALL;
    let is_good = false;
    case.all.says(&at, &Says::Runs { is_good, handles });
    let acts = case.acts();
    let expected = "ServiceWorker script evaluation failed".to_owned();
    assert_eq!(why(&acts, number), (Error::Type, expected));
    assert_eq!(told(&acts), ["ends 2", "answers"]);
    assert!(case.all.keys[KEY].all.is_empty());
    // One that does not install was there for a while.
    case.registers("https://a.test/");
    let at = begun(&case.gives(&[(SW, "1")]));
    case.runs(&at, ALL);
    case.is_over(&at, false);
    let acts = told(&case.acts());
    let end = &acts[acts.len() - 4..];
    assert_eq!(end, ["ends 4", "is [0, 0, 0]", "4 Redundant", "goes"]);
    assert!(case.all.keys[KEY].all.is_empty());
}

/// An address of another origin, or with a slash that is written so, is none that a renderer which does not lie asks for.
#[test]
fn an_address_is_of_the_document() {
    for (address, scope) in [
        ("https://b.test/sw.js", "https://a.test/"),
        (SW, "https://b.test/"),
        ("https://a.test/a%2Fsw.js", "https://a.test/"),
        ("data:text/javascript,1", "https://a.test/"),
    ] {
        let mut case = Case::new();
        let number = case.asks(registers(address, scope), None);
        assert_eq!(answer(&case.acts(), number), Some(Done::Apart), "{address}");
    }
}

/// Whether the next worker takes the place of the active one at once, or once nobody has that.
#[test]
fn a_new_worker_waits_for_the_documents_of_the_old() {
    for skips in [false, true] {
        let mut case = Case::new();
        let old = case.is_active("https://a.test/");
        assert!(
            case.all
                .reserves((KEY, "https://a.test/p"), (FetchId::for_test(1), false))
        );
        case.all.comes(FetchId::for_test(1), Some(root(1)));
        case.asks(Does::Updates { registration: 1 }, None);
        let new = begun(&case.gives(&[(SW, "2")]));
        case.runs(&new, ALL);
        case.is_over(&new, true);
        case.acts();
        let expected = [
            None,
            Some((new.worker, State::Installed)),
            Some((old.worker, State::Activated)),
        ];
        assert_eq!(case.states(), expected);
        match skips {
            true => {
                case.asks(Does::SkipsWaiting, Some(&new));
            }
            false => case.all.retains(|_| false),
        }
        let acts = told(&case.acts());
        let first = [
            format!("ends {}", old.worker),
            format!("{} Redundant", old.worker),
            format!("is [0, 0, {}]", new.worker),
        ];
        assert_eq!(acts[..3], first);
        assert_eq!(case.states()[2], Some((new.worker, State::Activating)));
    }
}

/// Bytes that are the same are no new worker, also those of what it imports.
#[test]
fn an_update_is_other_bytes() {
    let import = "https://a.test/i.js";
    let mut case = Case::new();
    case.registers("https://a.test/");
    let at = begun(&case.gives(&[(SW, "1")]));
    // What a registration that had no worker imports is asked of the server.
    assert_eq!(case.all.may_import(&at), Some(true));
    case.all.imports(&at, script(import, "a"));
    assert!(case.all.script(&at, SW).is_some());
    case.is_installed(&at);
    assert_eq!(case.all.may_import(&at), None);
    for (main, imported, is_new) in [("1", "a", false), ("1", "b", true), ("2", "a", true)] {
        let mut case = Case {
            all: ServiceWorkers::default(),
            last: 0,
        };
        let kept = at_kept(import);
        case.all.is_known(KEY, Some(&kept));
        let registration = case.all.keys[KEY].all[0].number;
        let number = case.asks(Does::Updates { registration }, None);
        let acts = case.gives(&[(SW, main), (import, imported)]);
        let begins = acts.iter().any(|act| matches!(act, Act::Begins(_)));
        assert_eq!(begins, is_new, "{main} {imported}");
        let done = (!is_new).then_some(Done::Has {
            registration,
            answer: 0,
        });
        assert_eq!(answer(&acts, number), done);
    }
}

/// The bytes that the profile has of a worker with one import.
fn at_kept(import: &str) -> Vec<u8> {
    let mut case = Case::new();
    case.registers("https://a.test/");
    let at = begun(&case.gives(&[(SW, "1")]));
    case.all.imports(&at, script(import, "a"));
    case.all.script(&at, SW);
    case.is_installed(&at);
    case.all.kept(KEY).expect("one is active")
}

#[test]
fn the_profile_has_what_was_installed() {
    let mut case = Case::new();
    assert_eq!(case.all.kept(KEY), None);
    case.is_active("https://a.test/a/");
    let kept = case.all.kept(KEY).expect("one is active");
    let mut next = ServiceWorkers::default();
    next.is_known(KEY, Some(&kept));
    let id = FetchId::for_test(1);
    assert!(!next.reserves((KEY, "https://a.test/b"), (id, false)));
    assert!(next.reserves((KEY, "https://a.test/a/b#c"), (id, false)));
    let told = next.serves(Client::Comes(id)).expect("it serves");
    assert_eq!(told.active.expect("a worker").state, State::Activated);
    // What nobody can read is nothing.
    let mut next = ServiceWorkers::default();
    next.is_known(KEY, Some(&kept[..kept.len() - 1]));
    assert!(!next.reserves((KEY, "https://a.test/a/b"), (id, false)));
}

/// What the profile has of a site that locks is not written, so it is the same as it is read again.
#[test]
fn a_site_that_locks_has_its_workers_end_and_no_registration_go() {
    let mut case = Case::new();
    let at = case.is_active("https://a.test/");
    let kept = case.all.kept(KEY).expect("one is active");
    let (client, documents) = (Client::Is(root(1)), [(root(1), "https://a.test/p")]);
    case.asks(Does::Claims, Some(&at));
    case.all.claims((KEY, 1), documents.into_iter());
    case.acts();
    case.all.fetches(client, fetch(1));
    case.acts();
    case.all.forgets_keys(|key| key != KEY);
    assert_eq!(case.acts(), []);
    case.all.forgets_keys(|key| key == KEY);
    let fails = Act::Fails(FetchId::for_test(1));
    assert_eq!(case.acts(), [Act::Ends(at), fails]);
    assert!(!case.all.knows(KEY) && case.all.serves(client).is_none());
    case.all.is_known(KEY, Some(&kept));
    let id = FetchId::for_test(2);
    assert!((case.all).reserves((KEY, "https://a.test/b"), (id, false)));
}

/// A request goes to the worker of its document, waits for one that is not active yet, and goes on or fails by what the worker says.
#[test]
fn a_request_has_its_answer_from_the_worker() {
    let mut case = Case::new();
    let at = case.is_active("https://a.test/");
    let client = Client::Is(root(1));
    assert!(!case.all.has_worker(client));
    let registration = 1;
    let documents = [(root(1), "https://a.test/p"), (root(2), "https://a.test/q")];
    case.asks(Does::Claims, Some(&at));
    assert_eq!(told(&case.acts()), ["claims", "answers"]);
    case.all.claims((KEY, registration), documents.into_iter());
    assert!(case.all.has_worker(client));
    for number in 1..=4 {
        case.all.fetches(client, fetch(number));
    }
    assert_eq!(
        told(&case.acts()),
        vec![format!("{} fetches", at.worker); 4]
    );
    let all = Vec::from_iter(
        case.all
            .version(&at)
            .unwrap()
            .run
            .as_ref()
            .unwrap()
            .events
            .keys(),
    );
    let all: Vec<u32> = all.into_iter().copied().collect();
    let passes = |number, is_prevented| Says::Passes {
        number,
        is_prevented,
    };
    case.all.says(&at, &passes(all[0], false));
    case.all.says(&at, &passes(all[1], true));
    assert_eq!(case.all.answers(&at, all[2]), Some(FetchId::for_test(3)));
    // Each is answered once.
    assert_eq!(case.all.answers(&at, all[2]), None);
    case.all.says(&at, &passes(all[0], true));
    assert_eq!(told(&case.acts()), ["goes on", "fails"]);
    case.all.gone(&at);
    assert_eq!(
        told(&case.acts()),
        [format!("ends {}", at.worker), "again".to_owned()]
    );
    // The next has a renderer anew.
    case.all.fetches(client, fetch(5));
    let expected = ["begins", "fetches"].map(|of| match of {
        "begins" => format!("begins {}", at.worker),
        of => format!("{} {of}", at.worker),
    });
    assert_eq!(told(&case.acts()), expected);
    case.all.drops(|_| false);
    assert_eq!(told(&case.acts()), [format!("{} drops", at.worker)]);
}

#[test]
fn a_worker_that_does_nothing_ends() {
    let mut case = Case::new();
    let at = case.is_active("https://a.test/");
    let now = Instant::now();
    let next = case.all.sweeps(now).expect("it ends by itself");
    assert!(next <= now + IDLE);
    assert!(case.acts().is_empty());
    case.all.sweeps(now + IDLE);
    assert_eq!(told(&case.acts()), [format!("ends {}", at.worker)]);
    // One that is at something too long is ended, and a document that it was to answer comes from the server.
    case.all
        .reserves((KEY, "https://a.test/"), (FetchId::for_test(9), false));
    let client = Client::Comes(FetchId::for_test(9));
    case.all.fetches(client, fetch(9));
    case.acts();
    case.all.sweeps(Instant::now() + EVENT);
    let acts = told(&case.acts());
    assert!(acts.contains(&"goes on".to_owned()), "{acts:?}");
}

/// It serves who has it until the last is gone, and is found by nobody. Registered again it is the same one.
/// One whose script never comes to its end is no worker, and its renderer goes.
#[test]
fn a_script_that_never_ends_is_ended() {
    let mut case = Case::new();
    let number = case.registers("https://a.test/");
    let at = begun(&case.gives(&[(SW, "for (;;);")]));
    let now = Instant::now();
    case.all.sweeps(now + EVENT - Duration::from_secs(1));
    assert_eq!(told(&case.acts()), Vec::<String>::new());
    case.all.sweeps(now + EVENT + Duration::from_secs(1));
    let acts = case.acts();
    assert!(acts.contains(&Act::Ends(at)));
    assert_eq!(why(&acts, number).0, Error::Type);
    assert!(case.all.keys[KEY].all.is_empty());
}

#[test]
fn one_that_is_unregistered_serves_on() {
    let mut case = Case::new();
    case.is_active("https://a.test/");
    let id = FetchId::for_test(1);
    case.all.reserves((KEY, "https://a.test/p"), (id, false));
    case.all.comes(id, Some(root(1)));
    let number = case.asks(Does::Unregisters { registration: 1 }, None);
    let acts = case.acts();
    assert_eq!(answer(&acts, number), Some(Done::Did { is: true }));
    assert_eq!(told(&acts), ["goes", "answers"]);
    assert!(case.all.has_worker(Client::Is(root(1))));
    assert!(
        !case
            .all
            .reserves((KEY, "https://a.test/p"), (FetchId::for_test(2), false))
    );
    let number = case.asks(Does::Unregisters { registration: 1 }, None);
    assert_eq!(answer(&case.acts(), number), Some(Done::Did { is: false }));
    let number = case.registers("https://a.test/");
    let has = Done::Has {
        registration: 1,
        answer: 0,
    };
    assert_eq!(answer(&case.acts(), number), Some(has));
    assert!(
        case.all
            .reserves((KEY, "https://a.test/p"), (FetchId::for_test(2), false))
    );
    case.all.comes(FetchId::for_test(2), None);
    case.asks(Does::Unregisters { registration: 1 }, None);
    case.all.retains(|_| false);
    let acts = told(&case.acts());
    assert_eq!(
        acts[acts.len() - 3..],
        ["is [0, 0, 0]", "2 Redundant", "goes"]
    );
    assert!(case.all.keys[KEY].all.is_empty());
    assert_eq!(case.all.kept(KEY), None);
}

#[test]
fn jobs_of_one_scope_are_done_one_after_the_other() {
    let mut case = Case::new();
    let first = case.registers("https://a.test/");
    let same = case.registers("https://a.test/");
    let gone = case.asks(Does::Unregisters { registration: 1 }, None);
    let acts = case.acts();
    let asks: Vec<&Asks> = acts
        .iter()
        .filter_map(|act| match act {
            Act::Asks(asks) => Some(asks),
            _ => None,
        })
        .collect();
    assert_eq!(asks.len(), 1);
    let asks = asks[0].clone();
    case.all.came(&asks, Ok(script(SW, "1")), false);
    let at = begun(&case.acts());
    case.runs(&at, ALL);
    let acts = case.acts();
    let has = Some(Done::Has {
        registration: 1,
        answer: 0,
    });
    assert_eq!(
        [first, same].map(|of| answer(&acts, of)),
        [has.clone(), has]
    );
    assert_eq!(answer(&acts, gone), None);
    case.is_over(&at, true);
    let did = Some(Done::Did { is: true });
    assert_eq!(answer(&case.acts(), gone), did);
}

#[test]
fn a_worker_that_serves_nobody_keeps_itself_up_no_longer_than_chrome_lets_it() {
    let mut case = Case::new();
    let at = case.is_active("https://a.test/");
    let registration = case.all.keys[KEY].all[0].number;
    let does = || Does::Updates { registration };
    let mut now = Instant::now();
    // Each is asked for when that of before is done.
    for wait in [0, 30, 60, 120] {
        case.asks(does(), Some(&at));
        assert!(!case.acts().iter().any(|act| matches!(act, Act::Asks(_))));
        now += Duration::from_secs(wait + 1);
        case.all.sweeps(now);
        let acts = case.acts();
        assert!(
            acts.iter().any(|act| matches!(act, Act::Asks(_))),
            "behind {wait} seconds"
        );
        for act in acts {
            if let Act::Asks(asks) = act {
                case.all.came(&asks, Ok(script(SW, "1")), false);
            }
        }
        case.acts();
    }
    let number = case.asks(does(), Some(&at));
    let (error, said) = why(&case.acts(), number);
    assert_eq!(error, Error::Abort);
    assert!(said.ends_with("self-update limit exceeded."), "{said}");
    // A page that it serves lets it begin anew.
    case.all
        .reserves((KEY, "https://a.test/p"), (FetchId::for_test(9), false));
    let number = case.asks(does(), Some(&at));
    assert!(answer(&case.acts(), number).is_none(), "it is asked for");
}

#[test]
fn messages_do_not_keep_workers_there() {
    let mut case = Case::new();
    let at = case.is_active("https://a.test/");
    // One that nobody ran has its renderer begun, and one that is none hears nothing.
    case.all.gone(&at);
    case.acts();
    assert_eq!(case.all.hears(&at, None), Some(1));
    assert_eq!(told(&case.acts()), ["begins 2"]);
    let key = KEY.to_owned();
    assert_eq!(case.all.hears(&At { key, worker: 9 }, None), None);
    // What it posts to itself ends with what it does, however often it does so.
    let until = |case: &mut Case, number| {
        let run = case.all.version(&at).and_then(|of| of.run.as_ref());
        run.expect("it runs").events[&number].1
    };
    let first = until(&mut case, 1);
    for number in 2..5 {
        assert_eq!(case.all.hears(&at, Some(&at)), Some(number));
        assert_eq!(until(&mut case, number), first);
        let number = number - 1;
        let is_good = true;
        case.all.says(&at, &Says::Ends { number, is_good });
    }
    let run = case.all.version(&at).and_then(|of| of.run.as_mut());
    for (_, until) in run.expect("it runs").events.values_mut() {
        *until = Instant::now() + WORTH / 2;
    }
    assert_eq!(case.all.hears(&at, Some(&at)), None);
    assert_eq!(case.all.hears(&at, None), Some(5));
}

/// Its script is asked for again once the document that a navigation brought is loaded, or gone.
#[test]
fn a_navigation_has_the_script_asked_for_again() {
    for loads in [true, false] {
        let mut case = Case::new();
        case.is_active("https://a.test/");
        let id = FetchId::for_test(1);
        case.all.reserves((KEY, "https://a.test/p"), (id, false));
        case.all.comes(id, Some(root(1)));
        let long = Instant::now() + EVENT;
        case.all.sweeps(long);
        assert!(!case.acts().iter().any(|act| matches!(act, Act::Asks(_))));
        match loads {
            true => case.all.is_loaded(root(1)),
            false => case.all.retains(|_| false),
        }
        // What it asks for yet is waited for.
        for asks in [FEW + 1, FEW] {
            case.all.are_quiet(Instant::now(), |_| asks);
        }
        case.all.sweeps(Instant::now());
        assert!(!case.acts().iter().any(|act| matches!(act, Act::Asks(_))));
        case.all.are_quiet(Instant::now() + QUIET, |_| 0);
        case.all.sweeps(Instant::now() + UPDATE);
        assert!(case.acts().iter().any(|act| matches!(act, Act::Asks(_))));
    }
}
