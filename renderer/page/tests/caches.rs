//! What a page does to its caches and what who runs it says of them, one act after another. What Chrome does within a page is in `cases/caches.html`,
//! where nobody keeps anything for it.

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret;
use renderer_page::caches::{Cache, Change, Does, Done, Entry, Of};
use renderer_page::{Answer, Changed, Filter, Own, Pages, Reply, Rest, Visit};

fn reply(url: &str, kind: Filter, body: &str) -> Reply {
    Reply {
        url: url.to_owned(),
        status: 200,
        kind,
        body: body.as_bytes().to_vec(),
        ..Reply::default()
    }
}

fn entry(number: u32, address: &str, kind: Filter) -> Entry {
    Entry {
        number,
        address: address.to_owned(),
        headers: Vec::new(),
        head: match kind {
            Filter::Opaque => Reply {
                kind,
                ..Reply::default()
            },
            kind => reply(address, kind, ""),
        },
        has_body: kind != Filter::Opaque,
    }
}

/// Runs the script at `https://a.test/`. `zone` answers what it does to its caches, with what changes them right behind that. What it did and printed.
fn run(
    script: &str,
    mut zone: impl FnMut(&Does) -> (Answer, Vec<Change>),
) -> (Vec<Does>, Vec<String>) {
    let store = renderer_page::asked_store();
    let mut pages = Pages::new(&store);
    let mut world = World::new(&renderer_page::heap(1 << 30));
    let sources = [("location.href", "https://a.test/")];
    let visit = Visit {
        is_plain: true,
        ..Visit::of(&sources)
    };
    pages.open(&mut world, &visit);
    let markup =
        format!("<script>(async () => {{ {script} }})().catch(e => print(e.name))</script>");
    let parser = Pages::parser(&world);
    let markup = Value::name(store.name(&markup).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
    let mut does = Vec::new();
    let mut open = Vec::new();
    loop {
        match pages.run(&mut world, &mut Work::new(1 << 20)) {
            Rest::Ask(asked) => {
                let sent = pages.sent(&world, asked);
                match sent.own {
                    Some(Own::Caches(kept)) => {
                        does.push(kept.clone());
                        open.push((asked.id, Some(kept)));
                    }
                    _ => open.push((asked.id, None)),
                }
            }
            Rest::Waits { .. } if !open.is_empty() => {
                let (id, kept) = open.remove(0);
                let (answer, changes) = match &kept {
                    Some(kept) => zone(kept),
                    None => (
                        Answer::Reply(reply("https://a.test/asked", Filter::Basic, "asked")),
                        Vec::new(),
                    ),
                };
                // Those of others that come before the answer, as a change that crosses it.
                for change in &changes {
                    let change = Changed::Caches { window: 0, change };
                    pages.changed(&mut world, &change);
                }
                pages.answer(&mut world, id, 7, answer);
            }
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, u32::MAX).expect("built");
            }
            Rest::Script(interpret::Rest::Read { text, entry, .. }) => {
                renderer_js::read(&store, &mut world, text, entry, u32::MAX).expect("built");
            }
            // It lets the time pass that its next task waits for.
            Rest::Waits { .. } | Rest::Quantum | Rest::Script(interpret::Rest::Quantum) => {}
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            Rest::Done => break,
            rest => panic!("{rest:?}"),
        }
    }
    assert_eq!(pages.threw(), [""; 0]);
    (does, std::mem::take(&mut pages.interpreter.printed))
}

fn found(entries: Vec<Entry>) -> Answer {
    let name = "v1".to_owned();
    Answer::Kept(Done::Found(vec![Cache {
        number: 1,
        name,
        entries,
    }]))
}

const SHOWS: &str = "const shows = async (r) => print(r ? r.type + ' ' + r.status + ' ' + await r.text() : 'none');";

#[test]
fn a_page_finds_what_was_kept_and_reads_a_body_as_it_wants_it() {
    let script = format!(
        "{SHOWS} print(await caches.keys(), await caches.has('v1')); const c = await caches.open('v1');
        await shows(await c.match('/a')); await shows(await caches.match('/o')); await shows(await c.match('/none'));"
    );
    let (does, printed) = run(&script, |does| {
        let answer = match does {
            Does::Finds => found(vec![
                entry(5, "https://a.test/a", Filter::Basic),
                entry(6, "https://a.test/o", Filter::Opaque),
            ]),
            Does::Reads(5) => Answer::Reply(reply("", Filter::Basic, "kept")),
            does => panic!("{does:?}"),
        };
        (answer, Vec::new())
    });
    assert_eq!(does, [Does::Finds, Does::Reads(5)]);
    assert_eq!(printed, ["v1 true", "basic 200 kept", "opaque 0 ", "none"]);
}

/// The page waits for a moment that is far off when the first answer comes, behind which it asks for more.
#[test]
fn an_answer_lets_no_time_pass_until_the_next_timer() {
    let script =
        "setTimeout(() => print('timer'), 10000); await caches.open('v1'); print('opened');";
    let (_, printed) = run(script, |does| {
        let done = match does {
            Does::Finds => Done::Found(Vec::new()),
            Does::Opens(name) => Done::Changed(Change::Opens {
                cache: 1,
                name: name.clone(),
            }),
            does => panic!("{does:?}"),
        };
        (Answer::Kept(done), Vec::new())
    });
    assert_eq!(printed, ["opened", "timer"]);
}

/// What it reads behind a change waits for that, and changes go one behind the other without a wait.
#[test]
fn acts_come_to_be_in_the_order_that_the_page_did_them() {
    let script = format!(
        "{SHOWS} const c = await caches.open('v2');
        const asked = await fetch('/asked');
        c.put('/made', new Response('one', {{ status: 201 }})); c.put('/asked', asked); c.match('/made').then(shows);
        print((await c.keys()).length, await c.delete('/asked'), await c.delete('/asked'), await caches.delete('v2'), await caches.has('v2'));
        await c.put('/late', new Response('late')); await shows(await c.match('/late'));"
    );
    let mut last = 10;
    let (does, printed) = run(&script, |does| {
        let done = match does {
            Does::Finds => Done::Found(Vec::new()),
            Does::Opens(name) => Done::Changed(Change::Opens {
                cache: 2,
                name: name.clone(),
            }),
            Does::Puts(2, new) if last < 12 => {
                last += 1;
                Done::Changed(Change::Puts {
                    cache: 2,
                    gone: Vec::new(),
                    entries: vec![entry(last, &new[0].address, Filter::Basic)],
                })
            }
            Does::TakesOut(2, entries) => Done::Changed(Change::TakesOut {
                cache: 2,
                entries: entries.clone(),
            }),
            Does::Deletes(2) => Done::Changed(Change::Deletes { cache: 2 }),
            _ => Done::Apart,
        };
        (Answer::Kept(done), Vec::new())
    });
    let made = |does: &Does| match does {
        Does::Puts(_, new) => match &new[0].of {
            Of::Made(head) => format!("made {}", head.status),
            of => format!("{of:?}"),
        },
        does => format!("{does:?}"),
    };
    let did: Vec<String> = does.iter().map(made).collect();
    let wanted = [
        "Finds",
        "Opens(\"v2\")",
        "made 201",
        // The page's own number of the request does not leave it.
        "Reply(7)",
        "TakesOut(2, [12])",
        "Deletes(2)",
        "made 200",
    ];
    assert_eq!(did, wanted);
    let wanted = [
        "default 201 one",
        "2 true false true false",
        "default 200 late",
    ];
    assert_eq!(printed, wanted);
}

/// Another document changed them on the way of what the page was told, and later.
#[test]
fn a_page_has_what_others_changed() {
    let script = format!(
        "{SHOWS} const c = await caches.open('v1'); print((await c.keys()).map(r => r.url)); await c.delete('/b');
        print((await c.keys()).map(r => r.url), await caches.keys()); await c.delete('/x'); print(await caches.keys());"
    );
    let mut asked = 0;
    let (does, printed) = run(&script, |does| match does {
        Does::Finds => {
            asked += 1;
            let mut all = vec![entry(1, "https://a.test/a", Filter::Basic)];
            all.extend((asked > 1).then(|| entry(2, "https://a.test/b", Filter::Basic)));
            let name = "other".to_owned();
            let crosses = (asked == 1).then_some(Change::Opens { cache: 3, name });
            (found(all), crosses.into_iter().collect())
        }
        Does::TakesOut(1, of) if of[..] == [2] => {
            let entries = vec![entry(4, "https://a.test/x", Filter::Basic)];
            let puts = Change::Puts {
                cache: 1,
                gone: vec![1],
                entries,
            };
            let name = "v3".to_owned();
            let entries = vec![2];
            let done = Done::Changed(Change::TakesOut { cache: 1, entries });
            let others = vec![puts, Change::Opens { cache: 9, name }];
            (Answer::Kept(done), others)
        }
        Does::TakesOut(1, of) if of[..] == [4] => (Answer::Kept(Done::Apart), vec![Change::Ends]),
        does => panic!("{does:?}"),
    });
    assert_eq!(does.len(), 4);
    assert_eq!(
        printed,
        [
            "https://a.test/a,https://a.test/b",
            "https://a.test/x v1,v3",
            ""
        ]
    );
}

#[test]
fn a_page_hears_that_it_keeps_too_much_or_that_nobody_keeps_it() {
    let script =
        "const c = await caches.open('v1'); await c.put('/a', new Response('a')); print('no');";
    let (_, printed) = run(script, |does| {
        let answer = match does {
            Does::Finds => found(Vec::new()),
            _ => Answer::Kept(Done::TooMuch),
        };
        (answer, Vec::new())
    });
    assert_eq!(printed, ["QuotaExceededError"]);
    let script = "const c = await caches.open('v1'); await c.put('/a', new Response('a')); print(await (await c.match('/a')).text());";
    let (does, printed) = run(script, |_| (Answer::Failed, Vec::new()));
    assert_eq!((does, printed), (vec![Does::Finds], vec!["a".to_owned()]));
}
