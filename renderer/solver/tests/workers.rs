//! Workers beside their page, on the visit and on the paths that the solver makes of it.

use renderer_faces::Shared;
use renderer_solver::record::Run;
use renderer_solver::service_workers::does::{Does, Done, Registration, Runs, State, Worker};
use renderer_solver::{
    Act, Answer, Ask, Came, Explorer, Input, Keys, Own, Pointer, Reply, Visit, Waits, Window,
};
use std::collections::BTreeSet;

const ADDRESS: &str = "https://a.test/p/";

fn visit(is_persons: bool) -> Visit<'static> {
    Visit {
        is_plain: is_persons,
        window: Window {
            view: [300, 200],
            ..Window::default()
        },
        ..Visit::of(&[("location.href", ADDRESS), ("window.name", "")])
    }
}

/// The script `w.js`, and an empty text for all else.
fn came(ask: &Ask, worker: &str) -> Came {
    let body = match ask.sent.address.ends_with("/w.js") {
        true => worker.as_bytes().to_vec(),
        false => Vec::new(),
    };
    let headers = vec![("content-type".to_owned(), "text/javascript".to_owned())];
    let answer = Answer::Reply(Reply {
        url: ask.sent.address.clone(),
        status: 200,
        headers,
        body: body.into(),
        ..Reply::default()
    });
    Came::Answer { answer, took: 5.0 }
}

const ENDLESS: &str = "onmessage = () => { for (;;); }; postMessage(0);";

/// The page of a worker that never ends its task, which still has its timer and hears a click.
const BESIDE: &str =
    "<!doctype html><button style='position: fixed; inset: 0; width: 100px'></button><script>
const w = new Worker('w.js');
w.onmessage = () => {
    w.postMessage(1);
    setTimeout(() => fetch('timer'), 500);
};
document.querySelector('button').onclick = () => fetch('click');
</script>";

#[test]
fn a_worker_that_never_ends_stops_nothing_of_its_page_on_a_path() {
    let store = renderer_page::asked_store();
    let mut explorer = Explorer::new(&store, BESIDE, &visit(false));
    explorer.calls_uncalled = false;
    explorer.measures_with(Box::new(Shared::default()));
    let mut asked = Vec::new();
    for _ in 0..4000 {
        explorer.turn(20_000);
        for ask in explorer.asks() {
            explorer.came(ask.number, came(&ask, ENDLESS));
            asked.push(ask.sent.address.trim_start_matches(ADDRESS).to_owned());
        }
        if ["timer", "click"]
            .iter()
            .all(|it| asked.iter().any(|asked| asked == it))
        {
            return;
        }
    }
    panic!("{asked:?}");
}

/// The clock of the page is the person's own, however fast the worker computes.
#[test]
fn a_worker_that_never_ends_stops_nothing_of_the_visit() {
    let store = renderer_page::asked_store();
    let mut page = Explorer::new(&store, BESIDE, &visit(true));
    page.measures_with(Box::new(Shared::default()));
    let mut asked = Vec::new();
    for at in (0..1000).map(f64::from) {
        page.clock(at);
        page.turn(20_000);
        for ask in page.asks() {
            page.came(ask.number, came(&ask, ENDLESS));
            asked.push((
                ask.sent.address.trim_start_matches(ADDRESS).to_owned(),
                ask.at,
            ));
        }
        let act = match at {
            200.0 => Act::Press(0, 1),
            220.0 => Act::Release(0, 1),
            _ => continue,
        };
        let (at_button, buttons) = ([50.0; 2], u32::from(at == 200.0));
        let pointer = Pointer {
            number: 0,
            act,
            at: at_button,
            screen: at_button,
            moved: [0.0; 2],
            buttons,
            keys: Keys::default(),
        };
        page.does(at, Input::Pointer(0, pointer));
    }
    let names: Vec<_> = asked.iter().map(|(name, _)| &name[..]).collect();
    assert_eq!(names, ["w.js", "click", "timer"]);
    let (click, timer) = (asked[1].1, asked[2].1);
    assert!((220.0..240.0).contains(&click), "{click}");
    assert!((505.0..530.0).contains(&timer), "{timer}");
}

/// A page that rests has its clock stand where it was, and its worker's goes on. An answer to that one comes when it came all the same.
#[test]
fn a_worker_has_its_answers_when_they_came_beside_a_page_that_rests() {
    let store = renderer_page::asked_store();
    let markup = "<!doctype html><script>const w = new Worker('w.js')</script>";
    let worker = "const next = () => setTimeout(() => fetch('b').then(next), 200); next();";
    let mut page = Explorer::new(&store, markup, &visit(true));
    page.measures_with(Box::new(Shared::default()));
    let (mut owed, mut asked) = (Vec::<Ask>::new(), Vec::new());
    for at in (0..1000).step_by(5).map(f64::from) {
        page.clock(at);
        page.turn(20_000);
        // As the zone has it: so long after it was asked as that was before now.
        for ask in std::mem::take(&mut owed) {
            let Came::Answer { answer, .. } = came(&ask, worker) else {
                unreachable!("it is one");
            };
            let took = at - ask.at;
            page.came(ask.number, Came::Answer { answer, took });
        }
        for ask in page.asks() {
            asked.push(at);
            owed.push(ask);
        }
    }
    assert_eq!(asked.len(), 5, "{asked:?}");
    assert!(asked[4] < 900.0, "{asked:?}");
}

/// What the page is told of an unknown keeps where it is from through both messages, so each answer of the worker is a path.
#[test]
fn a_message_keeps_the_source_of_what_it_holds() {
    let store = renderer_page::asked_store();
    let page = "<!doctype html><script>
        const w = new Worker('w.js');
        w.onmessage = e => { print(e.data); w.terminate(); };
        w.postMessage({ name });
        </script>";
    let worker = "onmessage = e => { if (e.data.name === 'a') postMessage('its name'); else postMessage('another'); }";
    let mut explorer = Explorer::new(&store, page, &visit(false));
    explorer.calls_uncalled = false;
    for turn in 0.. {
        assert!(turn < 10_000, "it does not end");
        let waits = explorer.turn(5000);
        for ask in explorer.asks() {
            explorer.came(ask.number, came(&ask, worker));
        }
        if matches!(waits, Waits::Nothing | Waits::Again(4..)) {
            break;
        }
    }
    assert_eq!(explorer.threw, []);
    let printed = explorer.ended.iter().flat_map(|end| &end.printed);
    let mut printed: Vec<_> = printed.cloned().collect();
    printed.sort();
    assert_eq!(printed, ["another", "its name"]);
}

/// A SharedWorker of a path is in its world, with the page and all that the page says to it: what nobody asks it for is found as in the page itself.
#[test]
fn a_shared_worker_is_in_the_world_of_its_page() {
    let store = renderer_page::asked_store();
    let page = "<!doctype html><script>
        const { port } = new SharedWorker('w.js', 'its name');
        port.onmessage = e => { print(e.data); port.close(); };
        port.postMessage({ name });
        </script>";
    let worker = "onconnect = ({ source }) => {
        source.onmessage = e => {
            if (e.data.name === 'a') { fetch('a'); source.postMessage('its name'); } else source.postMessage('another');
        };
    };";
    let mut explorer = Explorer::new(&store, page, &visit(false));
    explorer.calls_uncalled = false;
    let mut asked = Vec::new();
    for turn in 0.. {
        assert!(turn < 10_000, "it does not end");
        let waits = explorer.turn(5000);
        for ask in explorer.asks() {
            asked.push((
                ask.sent.address.trim_start_matches(ADDRESS).to_owned(),
                ask.marks,
            ));
            explorer.came(ask.number, came(&ask, worker));
        }
        if matches!(waits, Waits::Nothing | Waits::Again(4..)) {
            break;
        }
    }
    assert_eq!(explorer.threw, []);
    let printed = explorer.ended.iter().flat_map(|end| &end.printed);
    let mut printed: Vec<_> = printed.cloned().collect();
    printed.sort();
    assert_eq!(printed, ["another", "its name"], "{asked:?}");
}

const SERVICE: &str = "
onmessage = ({ data }) => { if (data.kind === 'sync') fetch('/api/sync', { method: 'POST', body: JSON.stringify(data) }); };
onfetch = (e) => {
    const url = new URL(e.request.url);
    if (url.pathname.startsWith('/app/old/')) return e.respondWith(fetch('/api/moved' + url.search));
    if (url.pathname.startsWith('/app/through/')) return e.respondWith(fetch(e.request));
    if (e.request.mode === 'navigate') return e.respondWith(fetch('/api/shell'));
    if (url.searchParams.get('v') === '2') return e.respondWith(fetch('/api/second'));
};";

/// Has a service worker of this script solved for so many turns, and gives what the paths asked for of the site, each path once, and what the
/// records say: the address, with a `?` for what no path has, and what tells it apart.
fn served(script: &str, turns: u32) -> (BTreeSet<String>, Vec<(String, u64)>) {
    let store = renderer_page::asked_store();
    let worker = Worker {
        number: 2,
        address: "https://a.test/sw.js".to_owned(),
        state: State::Parsed,
    };
    let registration = Registration {
        number: 1,
        scope: "https://a.test/app/".to_owned(),
        via_cache: 0,
        workers: [Some(worker.clone()), None, None],
        preloads: false,
        preload: "true".to_owned(),
    };
    let runs = Runs {
        worker,
        is_module: false,
        registration,
    };
    let visit = Visit {
        runs: Some(&runs),
        ..Visit::of(&[("location.href", "https://a.test/sw.js")])
    };
    solved(Explorer::new(&store, "", &visit), script, turns)
}

/// The same of a page.
fn solved(
    mut explorer: Explorer<'_>,
    script: &str,
    turns: u32,
) -> (BTreeSet<String>, Vec<(String, u64)>) {
    explorer.calls_uncalled = false;
    explorer.measures_with(Box::new(Shared::default()));
    let mut asked = BTreeSet::new();
    for _ in 0..turns {
        explorer.turn(20_000);
        for ask in explorer.asks() {
            let is_script = ask.sent.address.ends_with("/sw.js");
            let reply = Reply {
                url: ask.sent.address.clone(),
                status: 200,
                headers: vec![("content-type".to_owned(), "text/javascript".to_owned())],
                body: if is_script { script.into() } else { Vec::new() }.into(),
                ..Reply::default()
            };
            // The browser knows of no service worker, and whatever a path does to one is in its own world.
            let answer = match &ask.sent.own {
                Some(Own::Workers(Does::Finds)) => Answer::Served(Done::Found(Vec::new())),
                Some(_) => Answer::Served(Done::Apart),
                None => Answer::Reply(reply),
            };
            let path = ask.sent.address.trim_start_matches("https://a.test");
            asked.insert(path.to_owned());
            explorer.came(ask.number, Came::Answer { answer, took: 5.0 });
        }
    }
    let known = |runs: &Vec<Run>| {
        let text = runs.iter().map(|run| run.text.as_deref().unwrap_or("?"));
        text.collect::<String>()
    };
    let records = explorer.records.iter();
    let records = records.map(|of| (known(&of.address), of.alike)).collect();
    (asked, records)
}

/// What a service worker asks for behind events that nobody has it hear on the visit: a message of its site, a navigation and a request of a page, each
/// by the text that its listener asks about.
#[test]
fn a_service_worker_hears_what_its_listeners_ask_about() {
    let (asked, records) = served(SERVICE, 1500);
    for it in ["sync", "moved", "shell", "second"] {
        assert!(asked.contains(&format!("/api/{it}")), "{it}: {asked:?}");
    }
    let is_passed = asked.iter().any(|to| to.starts_with("/app/through/"));
    assert!(is_passed, "{asked:?}");
    // What it only passes on is no record.
    let is_own = |(to, _): &(String, u64)| !to.contains("/app/");
    assert!(records.iter().all(is_own), "{records:?}");
    // Which of the requests that it heard was the one is no other endpoint: with a query, without one, and with one that no path has yet.
    let moved = records.iter().filter(|(to, _)| to.contains("/api/moved"));
    let forms = moved.map(|(_, alike)| alike).collect::<BTreeSet<_>>();
    assert!(forms.len() <= 4, "{forms:?}");
}

const PUSHED: &str = "
onpush = (e) => {
    const { kind, id, title } = e.data.json();
    if (kind !== 'news') return;
    const shown = registration.showNotification(title, { data: { url: '/app/news/' + id }, actions: [{ action: 'like', title: 'Like' }] });
    e.waitUntil(shown.then(() => fetch('/api/delivered', { method: 'POST', body: id })));
};
onnotificationclick = (e) => {
    e.notification.close();
    if (e.action === 'like') return fetch('/api/like');
    e.waitUntil(clients.matchAll({ type: 'window' }).then(() => clients.openWindow(e.notification.data.url)));
};
onnotificationclose = (e) => { if (e.notification.tag === 'invoice') fetch('/api/dismissed'); };
onpushsubscriptionchange = (e) => {
    const options = { userVisibleOnly: true, applicationServerKey: 'BEl62iUYgUivxIkv69yViEuiBIa-Ib9-SkvMeAtA3LFgDzkrxZJjSgSnfckjBJuBkr3qBUYIHBQFLXYp5Nksh8U' };
    const sends = (now) => fetch('/api/subscribed', { method: 'POST', body: JSON.stringify({ old: e.oldSubscription.endpoint, now }) });
    e.waitUntil(registration.pushManager.subscribe(options).then(sends));
};";

/// The same of what no server of the test pushes, of a click on the notification that a path showed for it, and of one from before.
#[test]
fn a_service_worker_hears_what_is_pushed_and_clicked() {
    let (asked, records) = served(PUSHED, 1500);
    for it in ["delivered", "like", "dismissed", "subscribed"] {
        assert!(asked.contains(&format!("/api/{it}")), "{it}: {asked:?}");
    }
    let is_opened = |(to, _): &(String, u64)| to.starts_with("https://a.test/app/news/");
    assert!(records.iter().any(is_opened), "{records:?}");
}

/// What a page sends of a subscription that no visit of the test has: the person said nothing, and there is no push service.
#[test]
fn a_page_sends_the_subscription_that_it_gets() {
    let page = "<script>
        const applicationServerKey = 'BEl62iUYgUivxIkv69yViEuiBIa-Ib9-SkvMeAtA3LFgDzkrxZJjSgSnfckjBJuBkr3qBUYIHBQFLXYp5Nksh8U';
        const sends = (where) => (now) => fetch('/api/' + where, { method: 'POST', body: JSON.stringify(now) });
        (async () => {
            const { pushManager } = await navigator.serviceWorker.register('/sw.js');
            await navigator.serviceWorker.ready;
            const had = await pushManager.getSubscription();
            if (had) return sends('renewed')(had);
            const may = await Notification.requestPermission();
            if (may === 'denied') return fetch('/api/denied');
            if (may === 'granted') pushManager.subscribe({ userVisibleOnly: true, applicationServerKey }).then(sends('subscribed'));
        })();
    </script>";
    let store = renderer_page::asked_store();
    let visit = Visit::of(&[("location.href", "https://a.test/")]);
    let (asked, _) = solved(Explorer::new(&store, page, &visit), "", 600);
    for it in ["renewed", "denied", "subscribed"] {
        assert!(asked.contains(&format!("/api/{it}")), "{it}: {asked:?}");
    }
}

/// A function of the page that asks for nothing by itself is called in the place of others, and in no worker: an agent has none of another's functions.
#[test]
fn a_function_of_the_page_runs_in_no_worker() {
    let store = renderer_page::asked_store();
    let markup = "<!doctype html><script>
        window.users = { name: 'users', setup(of) {
            if (arguments.length < 3) throw new SyntaxError('26');
            for (let n = 0; n < 100000; n++);
            fetch('from/' + arguments[1]); } };
        const w = new Worker('w.js');</script>";
    let worker = "const setsUp = (part, given) => { const { setup } = part; setup(given, 'worker', 3); };
        const home = { setup(of) { return 1; } }, about = { setup(of) { return 2; } }, last = { setup(of) { return 3; } };
        for (const part of [home, about, last]) setsUp(part, {});";
    let mut explorer = Explorer::new(&store, markup, &visit(false));
    explorer.measures_with(Box::new(Shared::default()));
    let mut asked = BTreeSet::new();
    for _ in 0..3000 {
        explorer.turn(1000);
        for ask in explorer.asks() {
            let is_worker = ask.sent.address.ends_with("/w.js");
            let came = if is_worker {
                came(&ask, worker)
            } else {
                Came::Unsent
            };
            explorer.came(ask.number, came);
        }
        for record in explorer.records.drain(..) {
            let address = record
                .address
                .iter()
                .map(|run| run.text.as_deref().unwrap_or("{}"));
            asked.insert(address.collect::<String>().replace(ADDRESS, ""));
        }
    }
    assert_eq!(asked, BTreeSet::from(["w.js".to_owned()]));
}
