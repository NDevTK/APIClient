//! The page as a visitor has it who was here before.

use renderer_page::Visit;
use renderer_solver::record::Record;
use renderer_solver::{Answer, Came, Explorer, Reply, Waits};

const ADDRESS: &str = "https://a.test/p/";

/// The addresses that the page asks for in so many turns, each with what was made up for it, and how many findings there are.
fn seen(script: &str, turns: u32) -> (Vec<(String, Vec<String>)>, usize) {
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><body><script>{script}</script>");
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
    for _ in 0..turns {
        explorer.turn(1000);
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    let records = explorer.records.iter().map(|record| {
        let runs = record.address.iter();
        let to: String = runs.filter_map(|run| run.text.as_deref()).collect();
        (to.replace(ADDRESS, ""), record.made_up.clone())
    });
    (records.collect(), explorer.findings.len())
}

fn asked(script: &str, turns: u32) -> Vec<(String, Vec<String>)> {
    let (records, findings) = seen(script, turns);
    assert_eq!(findings, 0);
    records
}

/// What a page reads of a token before it takes somebody to be signed in: three parts, base64 as RFC 4648 §5 has it, JSON, and a time to come.
const READS: &str = "const parts = t => JSON.parse(atob(t.split('.')[1].replace(/-/g, '+').replace(/_/g, '/')));
    const signed = t => { try { return parts(t).exp > Date.now() / 1000 } catch { return false } };";

#[test]
fn a_page_whose_settings_hold_a_token_is_signed_in() {
    let script = format!(
        "{READS} const kept = localStorage.getItem('settings'), state = {{ token: null, dark: false, ...JSON.parse(kept ?? '{{}}') }};
        fetch(signed(state.token) ? 'views' : 'sign-in');"
    );
    let expected = [
        ("sign-in".to_owned(), Vec::new()),
        ("views".to_owned(), vec!["localStorage.settings".to_owned()]),
    ];
    assert_eq!(asked(&script, 16), expected);
}

#[test]
fn an_item_that_is_a_token_is_one_of_who_signed_in() {
    let script = format!(
        "{READS} const token = localStorage.token; fetch(token && signed(token) ? 'views' : 'sign-in');"
    );
    let expected = [
        ("sign-in".to_owned(), Vec::new()),
        ("views".to_owned(), vec!["localStorage.token".to_owned()]),
    ];
    assert_eq!(asked(&script, 16), expected);
}

/// Of the visit nothing is made up: a page that finds no item knows that, however often it asks.
#[test]
fn a_visit_has_no_item_that_it_did_not_find() {
    let script = "fetch(localStorage.k === undefined && localStorage.getItem('k') === null && localStorage.k !== 'v' ? 'none' : 'one');";
    let all = asked(script, 50);
    assert_eq!(all[0], ("none".to_owned(), Vec::new()));
    let mut others = all.iter().skip(1);
    assert!(
        others.all(|(to, made)| to == "one" && !made.is_empty()),
        "{all:?}"
    );
}

/// What the server says to who signed in has something in it: a list has one element where the page asks, so the first path comes to what lies
/// behind list upon list. The paths on which one has none, or a second, wait beside that.
#[test]
fn a_list_of_who_signed_in_has_an_element_or_none() {
    let script = "const token = localStorage.token;
        const go = (at, id) => fetch(at + '/' + id, { headers: { token } }).then(reply => reply.json()).then(({ all }) => {
            if (all.length === 0) return fetch('empty' + at);
            if (all.length > 1) return fetch('many' + at);
            for (const one of all) go(at + 1, 'of'); });
        if (token) go(1, 'of');";
    let all = asked(script, 40);
    let has = |of: &str| all.iter().any(|(to, _)| to == of);
    assert!(has("8/of"), "{all:?}");
    let all = asked(script, 400);
    let of = |of: &str| all.iter().find(|(to, _)| to == of).expect(of);
    for (_, made) in [of("empty1"), of("many1")] {
        assert_eq!(
            made[..],
            ["GET https://a.test/p/1/of", "localStorage.token"]
        );
    }
}

/// A page that looks whether its session is one takes a number of the reply to be a number, by whichever of the functions of ECMAScript asks that.
#[test]
fn a_number_of_who_signed_in_is_one() {
    let script = "if (localStorage.known) fetch('session', { method: 'POST' }).then(reply => reply.json()).then(session => {
            if (!Number.isFinite(session.ends)) throw new Error('ends');
            if (!Number.isInteger(session.id)) throw new Error('id');
            if (isNaN(session.level) || !isFinite(session.level) || Number.isNaN(session.level)) throw new Error('level');
            fetch('views'); }).catch(() => fetch('sign-in'));";
    let all = asked(script, 40);
    let of = |of: &str| all.iter().position(|(to, _)| to == of);
    assert!(
        of("views") < of("sign-in") && of("views").is_some(),
        "{all:?}"
    );
}

/// Nobody but the browser of who signed in has such an item, so what stands behind one is no attack, whatever an attacker's text does there.
#[test]
fn what_stands_behind_an_item_is_no_finding() {
    let sink = "document.body.innerHTML = name; fetch('shown');";
    let (_, findings) = seen(sink, 400);
    assert!(findings > 0, "the same without the item is one");
    let behind = format!("if (localStorage.token) {{ {sink} }}");
    let (records, findings) = seen(&behind, 400);
    assert_eq!(findings, 0);
    let made = vec!["localStorage.token".to_owned()];
    assert_eq!(records, [("shown".to_owned(), made)]);
}

/// Two paths of the visitor, which part at what a reply says, wait for the same answer, and go on at once when it comes.
#[test]
fn a_path_that_waited_finds_another_ahead() {
    let store = renderer_page::asked_store();
    let script = "const kept = localStorage.getItem('user');
        fetch('me').then(r => r.json()).then(me => {
            const is = kept === null ? 'none' : me.name ? 'named' : 'other';
            fetch('who').finally(() => fetch('then-' + is));
        });";
    let markup = format!("<!doctype html><body><script>{script}</script>");
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
    let mut who = Vec::new();
    for turn in 0..60 {
        explorer.turn(1000);
        for ask in explorer.asks() {
            match ask.sent.address.ends_with("who") {
                true => who.push(ask.number),
                false => explorer.came(ask.number, Came::Unsent),
            }
        }
        if turn >= 30 {
            for number in std::mem::take(&mut who) {
                explorer.came(number, Came::Unsent);
            }
        }
    }
    let records = explorer.records.iter();
    let last = records.map(|of| of.address.last().unwrap().text.clone().unwrap());
    let last: Vec<String> = last.filter(|of| of.contains("then")).collect();
    assert_eq!(last.len(), 3, "{last:?}");
}

/// What the server refuses who is not signed in is no answer to the visitor, whether a script takes the reply as it comes or whole.
#[test]
fn a_refusal_is_no_answer_to_who_was_here_before() {
    let fetches = "fetch('me').then(r => { if (r.ok) fetch('in'); })";
    let exchanges = "const x = new XMLHttpRequest(); x.open('GET', 'me');
        x.onload = () => { if (x.status < 400) fetch('in'); }; x.send();";
    for asks in [fetches, exchanges] {
        let store = renderer_page::asked_store();
        let markup = format!(
            "<!doctype html><body><script>if (localStorage.getItem('seen')) {{ {asks} }}</script>"
        );
        let visit = [("location.href", ADDRESS), ("window.name", "")];
        let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
        while !matches!(explorer.turn(1000), Waits::Nothing | Waits::Again(4..)) {
            for ask in explorer.asks() {
                let url = ask.sent.address.clone();
                let answer = Answer::Reply(Reply {
                    status: 401,
                    url,
                    body: b"{\"detail\":\"no\"}".as_slice().into(),
                    ..Reply::default()
                });
                explorer.came(ask.number, Came::Answer { answer, took: 5.0 });
            }
        }
        let is_in =
            |of: &Record| of.address[0].text.as_deref() == Some(&format!("{ADDRESS}in")[..]);
        assert!(explorer.records.iter().any(is_in), "{asks}");
    }
}

/// Who drives the page stops where nothing waits: a page that only the visitor has something to do on is no such.
#[test]
fn a_page_ends_behind_its_visitor() {
    let store = renderer_page::asked_store();
    let markup =
        "<!doctype html><body><script>if (localStorage.getItem('seen')) fetch('session')</script>";
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, markup, &Visit::of(&visit));
    while explorer.turn(1000) != Waits::Nothing {
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    assert_eq!(explorer.records.len(), 1);
}

/// A number of which the path knows no more than where it lies is one that lies there, where the page has a timer wait so long.
#[test]
fn a_number_that_nobody_knows_is_waited_for() {
    let script =
        "if (localStorage.getItem('seen')) fetch('session').then(r => r.json()).then(got => {
            const ends = got.ends ?? 0;
            if (ends > 10 && ends < 1000) setTimeout(() => fetch('renewed'), ends - 5);
        })";
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><body><script>{script}</script>");
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
    while !matches!(explorer.turn(1000), Waits::Nothing | Waits::Again(4..)) {
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    let gaps: Vec<&str> = explorer.ended.iter().filter_map(|end| end.gap).collect();
    assert_eq!(gaps, [""; 0]);
}

/// How much work was done until the page asked for this address.
fn work_until(script: &str, address: &str) -> u64 {
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><body><script>{script}</script>");
    let visit = [("location.href", ADDRESS), ("window.name", "")];
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(&visit));
    let mut work = 0;
    let address = format!("{ADDRESS}{address}");
    let is_it = |of: &Record| of.address[0].text.as_deref() == Some(&address[..]);
    while !explorer.records.iter().any(is_it) {
        let waits = explorer.turn(1000);
        assert!(!matches!(waits, Waits::Nothing), "it never asked for that");
        work += explorer.spent();
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    work
}

/// A page that renews its session with each reply comes to nothing new, for ever, and what else a visitor may find there does not wait for it.
#[test]
fn who_renews_a_session_for_ever_has_few_turns() {
    let slow = "if (localStorage.getItem('plan')) {
            let steps = 0; const step = () => {
                for (let i = 0; i < 3000; i++) {}
                if (++steps < 40) setTimeout(step, 10); else fetch('deep'); };
            step(); }";
    let renews = "const renew = async () => {
            const s = await (await fetch('session')).json(); const ends = s.ends ?? 0; if (ends > 10) setTimeout(renew, ends - 5); };
        if (localStorage.getItem('token')) renew(); else ";
    let alone = work_until(slow, "deep");
    let beside = work_until(&format!("{renews}\n{slow}"), "deep");
    // The visit has every other turn, and what stands behind an item half a share.
    assert!(
        beside < alone * 5 / 2,
        "{beside} units of work, and {alone} alone"
    );
}

/// A list that is the whole of a reply, as one that is a member of it: also where the page passes it through promises, which ask it for `then`.
#[test]
fn a_reply_of_who_signed_in_may_be_a_list_itself() {
    let script = "if (localStorage.getItem('seen')) fetch('chats').then(r => r.json()).then(l => l)
        .then(all => all ? all.map(of => ({...of, at: 1})) : []).then(all => fetch('shown-' + all.length));";
    let all = asked(script, 40);
    let has = |of: &str| all.iter().any(|(to, _)| to == of);
    assert!(has("shown-1") && has("shown-0"), "{all:?}");
}

/// An app is shown to who has one of the roles that it writes down: the visitor has the first, and one who has none goes on beside.
#[test]
fn who_signed_in_has_one_of_the_roles_that_the_page_knows() {
    let script = "if (localStorage.getItem('seen')) fetch('me').then(r => r.json()).then(me => {
            if (!['user', 'admin'].includes(me.role)) return fetch('pending');
            fetch(me.role === 'admin' ? 'all' : 'own');
        })";
    let all = asked(script, 40);
    let of = |of: &str| all.iter().position(|(to, _)| to == of);
    assert!(of("own") < of("pending") && of("own").is_some(), "{all:?}");
    assert!(of("all").is_some(), "{all:?}");
}

/// A page puts what it was given under an identifier of it: that is no name which every object has.
#[test]
fn what_has_an_identifier_is_found_by_it() {
    let script = "if (localStorage.getItem('seen')) fetch('folders').then(r => r.json()).then(all => {
            const by = {};
            for (const one of all) by[one.id] = { ...one };
            for (const one of all) if (one.parent && by[one.parent]) by[one.parent].inside = [...by[one.parent].inside ?? [], one.id];
            fetch(Object.keys(by).length ? 'some' : 'none');
        })";
    let all = asked(script, 40);
    let of = |of: &str| all.iter().position(|(to, _)| to == of);
    assert!(of("some").is_some_and(|at| at <= 1), "{all:?}");
}

/// A library that asks any value whether it is one of its own finds no reply to be one, first, nor learns the page that its members are objects.
#[test]
fn a_mark_that_a_library_looks_for_is_in_no_reply() {
    let script = "const own = v => v && v.isOwn ? v.held : v;
        [{ a: 1 }, { b: 1 }, { c: 1 }, { d: 1 }, 'text', 5].forEach(own);
        if (localStorage.getItem('seen')) fetch('me').then(r => r.json()).then(me => {
            const [name, all] = [own(me.name), own(me.all)];
            if (name === undefined || all === undefined) return fetch('marked');
            all.map(one => fetch('of-one'));
        })";
    let all = asked(script, 60);
    let of = |of: &str| all.iter().position(|(to, _)| to == of);
    assert!(of("of-one").is_some(), "{all:?}");
    assert!(
        of("marked").is_none_or(|at| at > of("of-one").unwrap()),
        "{all:?}"
    );
}

/// A router takes what a loader gave it for a response where it has the members of one, and draws an error where that has no methods: no reply that a
/// server sends does that, so the path on which it is none leads.
#[test]
fn what_no_reply_lets_the_page_do_is_no_view_of_the_visitor() {
    let script = "const slow = (count, then) => { for (let i = 0; i < 3000; i++) {} setTimeout(() => count ? slow(count - 1, then) : then(), 5); };
        if (localStorage.getItem('seen')) fetch('settings').then(r => r.json()).then(found => {
            const is_response = typeof found.status === 'number' && typeof found.headers === 'object' && found.headers;
            return is_response ? found.headers.get('type') : found;
        }).then(() => slow(20, () => fetch('shown')), () => slow(10, () => fetch('error')));";
    let all = asked(script, 400);
    let of = |of: &str| all.iter().position(|(to, _)| to == of);
    assert!(
        of("shown") < of("error") && of("shown").is_some() || of("error").is_none(),
        "{all:?}"
    );
}

/// A page that goes to what a reply names comes to it: an identifier that is made up has something in it, as each part of an address.
#[test]
fn what_a_made_up_reply_names_has_a_name() {
    let script =
        "if (localStorage.getItem('seen')) fetch('list').then(r => r.json()).then(([first]) => {
            const to = `/of/${first.id}`;
            if (/^\\/of\\/[^/]+$/.test(to)) fetch('there'); else fetch('nowhere');
        })";
    let all = asked(script, 60);
    let of = |of: &str| all.iter().position(|(to, _)| to == of);
    assert!(of("there").is_some(), "{all:?}");
    assert!(
        of("nowhere").is_none_or(|at| at > of("there").unwrap()),
        "{all:?}"
    );
}
