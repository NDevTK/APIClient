//! Replies that nobody sent: a page is driven with a server that answers its visit alone, and what its other paths ask for behind a reply is
//! compared.

use renderer_solver::{Answer, Came, Explorer, Reply, Visit, Waits};

const ADDRESS: &str = "https://a.test/p/";

const VISIT: &[(&str, &str)] = &[("location.href", ADDRESS), ("window.name", "")];

/// Has the page explored, whose visit's requests get this status and body.
fn explore<T>(script: &str, status: u16, body: &str, take: impl Fn(&Explorer<'_>) -> T) -> T {
    within(1 << 33, script, status, body, take)
}

fn within<T>(
    ceiling: usize,
    script: &str,
    status: u16,
    body: &str,
    take: impl Fn(&Explorer<'_>) -> T,
) -> T {
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let mut explorer = Explorer::within(ceiling, &store, &markup, &Visit::of(VISIT));
    explorer.calls_uncalled = false;
    for turn in 0.. {
        assert!(turn < 100_000, "it does not end: {script}");
        let waits = explorer.turn(1000);
        let asks = explorer.asks();
        if asks.is_empty() && matches!(waits, Waits::Nothing | Waits::Again(4..)) {
            break;
        }
        for ask in asks {
            let answer = Answer::Reply(Reply {
                status,
                body: body.as_bytes().to_vec(),
                ..Reply::default()
            });
            let came = match ask.marks == Default::default() {
                true => Came::Answer { answer, took: 1.0 },
                false => Came::Unsent,
            };
            explorer.came(ask.number, came);
        }
    }
    let gaps: Vec<_> = explorer.ended.iter().filter_map(|end| end.gap).collect();
    assert_eq!(gaps, [""; 0]);
    take(&explorer)
}

/// The path of the address of each record, with an unknown as `{}`, and what is made up on the way to it.
fn records(explorer: &Explorer<'_>) -> Vec<(String, String)> {
    let mut all: Vec<_> = explorer
        .records
        .iter()
        .map(|record| {
            let runs = record.address.iter();
            let address: String = runs
                .map(|run| {
                    run.text
                        .as_deref()
                        .filter(|_| run.from.is_empty())
                        .unwrap_or("{}")
                })
                .collect();
            (
                address.replace(ADDRESS, ""),
                record.made_up.join(", ").replace(ADDRESS, ""),
            )
        })
        .collect();
    all.sort();
    all.dedup();
    all
}

fn pairs(all: &[(String, String)]) -> Vec<(&str, &str)> {
    all.iter().map(|(of, made)| (&of[..], &made[..])).collect()
}

/// A path that does not leave is given a reply with nothing in it, and what the page asks of that leads on.
#[test]
fn what_stands_behind_a_request_that_did_not_leave_is_seen() {
    let script = "if (name === 'a') fetch('me').then(r => r.json()).then(me => {
        if (me.admin) fetch('admin');
        if (me.plan === 'pro') fetch('billing?plan=' + me.plan);
        fetch('users/' + me.id); });";
    let all = explore(script, 200, "", records);
    let me = "GET me";
    assert_eq!(
        pairs(&all),
        [
            ("admin", me),
            ("billing?plan={}", me),
            ("me", ""),
            ("users/{}", me)
        ]
    );
}

/// A member that is there and is a text has what each text has, though the reply at hand holds none.
#[test]
fn a_member_that_is_a_text_has_its_methods() {
    let script = "if (name === 'a') fetch('me').then(r => r.json()).then(me => {
        const { nick } = me;
        if (nick && typeof nick === 'string') fetch('nick/' + typeof nick.toString() + typeof nick.length + nick.length); });";
    let all = explore(script, 200, "", records);
    let me = "GET me";
    assert_eq!(pairs(&all), [("me", ""), ("nick/stringnumber{}", me)]);
}

/// What a server says beside a refusal is not what it would have sent: the arm in which it did not refuse reads a text of its own.
#[test]
fn a_refusal_has_another_side() {
    let script = "fetch('me').then(r => { if (!r.ok) { print('in: ' + r.status); return fetch('login'); }
        return r.json().then(me => { if (me.error) print('never'); if (me.staff) fetch('staff'); fetch('teams/' + me.team); }); });";
    let all = explore(script, 401, "{\"error\":\"no\"}", |explorer| {
        let of_visit = explorer.ended.iter().filter(|end| end.is_visits);
        let printed: Vec<_> = of_visit.map(|end| end.printed.join("|")).collect();
        assert_eq!(printed.len(), 1, "{printed:?}");
        assert!(printed[0].ends_with("401"), "{printed:?}");
        records(explorer)
    });
    let me = "GET me";
    assert_eq!(
        pairs(&all),
        [("login", ""), ("me", ""), ("staff", me), ("teams/{}", me)]
    );
}

/// One that succeeded is what the server sent, which nobody asks for another status.
#[test]
fn a_success_costs_no_path() {
    let script = "fetch('me').then(r => { if (r.status >= 400 || !r.ok) print('fails'); else print('is'); });";
    let printed = explore(script, 200, "{}", |explorer| {
        let ended = explorer.ended.iter();
        ended.map(|end| end.printed.join("|")).collect::<Vec<_>>()
    });
    assert_eq!(printed, ["is"]);
}

/// Whatever a page asks of a status, one that a server can send has the answer, or the arm runs with its answer given.
#[test]
fn a_status_is_a_status() {
    // With credentials a refusal would have a visitor beside it who has another reply.
    let script = "fetch('me', { credentials: 'omit' }).then(r => { const s = r.status;
        if (!s) print('none'); else if (s >= 500) print('server'); else if (s === 418) print('teapot');
        else if (typeof s === 'string' || s == null) print('never'); else if (s > 599) print('beyond'); else print('is'); });";
    let mut held = explore(script, 404, "", |explorer| {
        let ended = explorer.ended.iter().filter(|end| end.given == 1);
        let ended = ended.map(|end| (end.printed.join("|"), end.held[0].1.clone()));
        ended.collect::<Vec<_>>()
    });
    held.sort();
    let held: Vec<_> = held.iter().map(|(is, of)| (&is[..], &of[..])).collect();
    assert_eq!(held, [("server", "500"), ("teapot", "418")]);
}

/// A reply that nobody sent is nothing of an attacker's.
#[test]
fn a_made_up_reply_proves_nothing() {
    let script = "if (name === 'a') fetch('me').then(r => r.json()).then(me => { document.body.innerHTML = me.bio; });";
    let found = explore(script, 200, "", |explorer| explorer.findings.len());
    assert_eq!(found, 0);
}

/// Paths that there is no memory for run again, and are given the same replies.
#[test]
fn worlds_that_are_made_again_have_their_made_up_replies() {
    let script = "var kept = [];
        function fill() { for (var i = 0; i < 30000; i++) kept.push({ i: i }); }
        function get(a) { return fetch(a).then(r => { if (!r.ok) throw 0; return r.json(); }).then(of => { fill(); return of; }); }
        get('me').then(me => { if (me.a) get('a').then(of => { if (of.b) get('b/' + of.id); else fetch('no'); });
            if (me.c === 'd') get('d').then(of => get('e/' + of.f)); });";
    let take = |explorer: &Explorer<'_>| (records(explorer), explorer.records.len());
    let free = within(1 << 33, script, 403, "no", take);
    let short = within(1 << 27, script, 403, "no", take);
    assert_eq!(free, short);
    let last = "GET d, GET me";
    assert!(
        free.0.contains(&("e/{}".to_owned(), last.to_owned())),
        "{:?}",
        free.0
    );
}

/// A page that counts the members of an object has a path for each count, and each such path pays for telling its names apart: a million units
/// of work are no more paths than that is.
#[test]
fn a_count_of_members_is_paid_for() {
    let script = "fetch('v').then(r => r.json()).then(d => fetch('n/' + Object.keys(d).length));";
    let store = renderer_page::asked_store();
    let markup = format!("<!doctype html><script>{script}</script>");
    let mut explorer = Explorer::new(&store, &markup, &Visit::of(VISIT));
    let mut work = 0;
    while work < 1_000_000 {
        explorer.turn(1000);
        work += explorer.spent();
        for ask in explorer.asks() {
            explorer.came(ask.number, Came::Unsent);
        }
    }
    let of = |text: &str| text.rsplit_once("n/")?.1.parse::<u32>().ok();
    let runs = explorer.records.iter().flat_map(|of| &of.address);
    let most = runs.filter_map(|run| of(run.text.as_deref()?)).max();
    assert!(
        most.is_some_and(|most| (20..200).contains(&most)),
        "{most:?}"
    );
}
