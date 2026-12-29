//! What a page says of its databases to who runs it, and what that says of them. What Chrome does within a page is in the cases `idb-…`, where nobody
//! keeps anything for it.

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret;
use renderer_page::databases::{Change, Commit, Does, Done, Store};
use renderer_page::{Answer, Changed, Own, Pages, Rest, Visit};

const HELPS: &str = "const asked = (r) => new Promise((good, bad) => { r.onsuccess = () => good(r.result); r.onerror = () => bad(r.error); });
    const over = (t) => new Promise((r) => { t.oncomplete = () => r('complete'); t.onabort = () => r('abort ' + t.error?.name); });
    const opens = (version, upgrades) => { const r = indexedDB.open('d', version); r.onupgradeneeded = () => upgrades(r.result, r.transaction); r.onblocked = () => print('blocked'); return asked(r); };";

/// Runs the script at `https://a.test/`. `zone` answers what it does to its databases, with what others do right behind that. What it did and printed.
fn run(
    script: &str,
    mut zone: impl FnMut(&Does) -> (Done, Vec<Change>),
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
    let markup = format!(
        "<script>{HELPS} (async () => {{ {script} }})().catch(e => print(e.name))</script>"
    );
    let parser = Pages::parser(&world);
    let markup = Value::name(store.name(&markup).0);
    Parser::feed(&mut world.mem, parser, markup);
    Parser::close(&mut world.mem, parser);
    let (mut does, mut open) = (Vec::new(), Vec::new());
    loop {
        match pages.run(&mut world, &mut Work::new(1 << 20)) {
            Rest::Ask(asked) => {
                let own = pages.sent(&world, asked).own;
                let Some(Own::Databases(asks)) = own else {
                    panic!("it asks for nothing else");
                };
                does.push(asks.clone());
                open.push((asked.id, asks));
            }
            Rest::Waits { .. } if !open.is_empty() => {
                let (id, asks) = open.remove(0);
                let (done, changes) = zone(&asks);
                pages.answer(&mut world, id, 0, Answer::Databases(done));
                for change in &changes {
                    let change = Changed::Databases { window: 0, change };
                    pages.changed(&mut world, &change);
                }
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

/// A zone in which the page is the only one, whose database has this.
fn alone(found: &Commit) -> impl FnMut(&Does) -> (Done, Vec<Change>) {
    move |does| {
        let done = match does {
            Does::Comes { reads, .. } => Done::Turn {
                turn: 3,
                found: reads.then(|| found.clone()),
            },
            Does::Tells { .. } | Does::Waits { .. } => Done::Told { is_alone: true },
            _ => Done::Did,
        };
        (done, Vec::new())
    }
}

fn commits(does: &[Does]) -> Vec<&Commit> {
    let commit = |does| match does {
        &Does::Commits { ref commit, .. } => Some(commit),
        _ => None,
    };
    does.iter().filter_map(commit).collect()
}

fn names(does: &[Does]) -> Vec<String> {
    let name = |does: &Does| {
        let whole = format!("{does:?}");
        whole.split(' ').next().expect("a first word").to_owned()
    };
    does.iter().map(name).collect()
}

/// What the first page of `made` leaves: a store with an index and two records.
fn made() -> Commit {
    let script = "const db = await opens(2, (db) => { const s = db.createObjectStore('s', { keyPath: 'id' }); s.createIndex('i', 'of', { multiEntry: true });
        s.put({ id: 1, of: ['x', 'y'], at: new Date(5) }); s.put({ id: 'two', of: 'x' }); db.createObjectStore('n', { autoIncrement: true }).add('first'); });
        print(db.version); db.close();";
    let (does, printed) = run(script, alone(&Commit::default()));
    assert_eq!(printed, ["2"]);
    assert_eq!(
        names(&does),
        ["Comes", "Tells", "Commits", "Leaves", "Closes"]
    );
    let [commit] = commits(&does)[..] else {
        panic!("{does:?}");
    };
    commit.clone()
}

#[test]
fn the_next_page_has_what_the_first_committed() {
    let commit = made();
    let counts: Vec<_> = commit.stores.iter().map(|of| of.entries.len()).collect();
    assert_eq!((commit.version, counts), (2, vec![2, 1]));
    let script = "const db = await opens(); print([...db.objectStoreNames]); let t = db.transaction(['s', 'n'], 'readwrite'), s = t.objectStore('s');
        print(JSON.stringify(await asked(s.getAll())), await asked(s.index('i').getAllKeys('x')));
        s.put({ id: 1, of: 'z' }); s.delete('two'); print(await asked(t.objectStore('n').add('second'))); print(await over(t));
        t = db.transaction('s'); print(await asked(t.objectStore('s').index('i').count()), await over(t));";
    let (does, printed) = run(script, alone(&commit));
    assert_eq!(
        printed,
        [
            "n,s",
            r#"[{"id":1,"of":["x","y"],"at":"1970-01-01T00:00:00.005Z"},{"id":"two","of":"x"}] 1,two"#,
            "2",
            "complete",
            "1 complete"
        ]
    );
    assert_eq!(
        names(&does),
        ["Comes", "Leaves", "Locks", "Commits", "Locks", "Unlocks"]
    );
    let [change] = commits(&does)[..] else {
        panic!("{does:?}");
    };
    // What did not change is not said again.
    let of = |of: &Store| {
        (
            of.head.is_some(),
            of.is_cleared,
            of.gone.len(),
            of.entries.len(),
        )
    };
    let all: Vec<_> = change.stores.iter().map(of).collect();
    assert_eq!(all, [(false, false, 1, 1), (false, false, 0, 1)]);
}

/// Web Cryptography API §13.5: a key that no script may read is the same one for the next page.
#[test]
fn a_key_that_was_kept_does_what_it_did() {
    let script = "const ec = { name: 'ECDSA', namedCurve: 'P-256' }, raw = new Uint8Array(16).fill(7), made = [await crypto.subtle.generateKey(ec, false, ['sign', 'verify']), await crypto.subtle.generateKey('X25519', false, ['deriveBits']),
        await crypto.subtle.importKey('raw', raw, 'AES-GCM', false, ['encrypt']), await crypto.subtle.importKey('raw', raw, { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']), await crypto.subtle.importKey('raw', raw, 'HKDF', false, ['deriveBits'])];
        await opens(1, (db) => db.createObjectStore('k').put(made, 0)); print('kept');";
    let (does, printed) = run(script, alone(&Commit::default()));
    assert_eq!(printed, ["kept"]);
    let script = "const db = await opens(), [pair, agreed, aes, hmac, hkdf] = await asked(db.transaction('k').objectStore('k').get(0)), word = new Uint8Array(3), how = { name: 'ECDSA', hash: 'SHA-256' };
        print(pair.privateKey.extractable, pair.privateKey.usages, await crypto.subtle.verify(how, pair.publicKey, await crypto.subtle.sign(how, pair.privateKey, word), word));
        print((await crypto.subtle.deriveBits({ name: 'X25519', public: agreed.publicKey }, agreed.privateKey, 256)).byteLength, (await crypto.subtle.sign('HMAC', hmac, word)).byteLength);
        print(aes.algorithm.length, hkdf.algorithm.name, hmac.algorithm.hash.name, hmac.algorithm.length);";
    let (_, printed) = run(script, alone(commits(&does)[0]));
    assert_eq!(
        printed,
        ["false sign true", "32 32", "128 HKDF SHA-256 128"]
    );
}

#[test]
fn a_page_hears_of_what_others_do() {
    let first = made();
    let script = "const db = await opens(); db.onversionchange = (e) => print(e.oldVersion, e.newVersion); db.onclose = () => { print('closed'); try { db.transaction('n'); } catch (e) { print(e.name); } };
        print(await asked(db.transaction('n').objectStore('n').getAll())); const t = db.transaction('n', 'readwrite'), end = over(t);
        print(await asked(t.objectStore('n').getAll())); print(await end);";
    // Another page adds a record before the second transaction, wants a new version while it runs, and then all is gone.
    let mut second = first.clone();
    second.stores.retain(|of| of.entries.len() == 1);
    second.stores[0].head = None;
    second.stores[0].is_cleared = false;
    second.stores[0].entries[0].key = vec![1, 0, 0, 0, 0, 0, 0, 0, 0x40];
    let name: Vec<u16> = "d".encode_utf16().collect();
    let mut locks = 0;
    let mut alone = alone(&first);
    let (does, printed) = run(script, |does| {
        let (done, mut changes) = alone(does);
        let name = name.clone();
        match does {
            Does::Unlocks { .. } if locks == 1 => changes.push(Change::Commits {
                name,
                commit: second.clone(),
            }),
            Does::Locks { .. } => {
                locks += 1;
                if locks == 2 {
                    changes.push(Change::Tells {
                        name,
                        turn: 9,
                        versions: [2, 3],
                    });
                }
            }
            Does::Heard { turn, holds, .. } => {
                assert_eq!((*turn, *holds), (9, true));
                changes.push(Change::Ends);
            }
            _ => {}
        }
        (done, changes)
    });
    assert!(names(&does).contains(&"Heard".to_owned()), "{does:?}");
    // It hears of the version while its transaction goes on.
    let at = |of: &str| printed.iter().position(|line| line == of);
    assert!(
        at("2 3").is_some() && at("2 3") < at("closed"),
        "{printed:?}"
    );
    let own = printed.iter().filter(|line| *line != "2 3");
    let own: Vec<&str> = own.map(|line| &line[..]).collect();
    let wanted = [
        "first",
        "first,first",
        "complete",
        "closed",
        "InvalidStateError",
    ];
    assert_eq!(own, wanted);
}

#[test]
fn a_commit_that_is_too_much_is_none() {
    let first = made();
    let script = "const db = await opens(); let t = db.transaction('n', 'readwrite'); t.objectStore('n').add('much'); print(await over(t));
        print(await asked(db.transaction('n').objectStore('n').getAll()));";
    let mut alone = alone(&first);
    let (_, printed) = run(script, |does| match does {
        Does::Commits { .. } => (Done::TooMuch, Vec::new()),
        does => alone(does),
    });
    assert_eq!(printed, ["abort QuotaExceededError", "first"]);
}

/// The path goes on with what it has where nobody keeps anything for it.
#[test]
fn a_page_that_nobody_keeps_anything_for_has_it_itself() {
    let script = "let db = await opens(1, (db) => db.createObjectStore('n', { autoIncrement: true })); const t = db.transaction('n', 'readwrite'); t.objectStore('n').add('a');
        print(await over(t)); db.close(); db = await opens(); print(await asked(db.transaction('n').objectStore('n').getAll()), (await indexedDB.databases())[0].name);";
    let (does, printed) = run(script, |_| (Done::Apart, Vec::new()));
    assert_eq!(printed, ["complete", "a d"]);
    assert_eq!(names(&does), ["Comes", "Lists"]);
}

/// All ends while the page waits at its turn for the connection of another: the turn is over, and at its next one there is nothing.
#[test]
fn a_request_that_has_its_turn_as_all_ends_waits_for_another() {
    let first = made();
    let script = "const db = await opens(7, (db) => { print(db.objectStoreNames.length); db.createObjectStore('n'); }); print(db.version, db.objectStoreNames.length);";
    let mut alone = alone(&first);
    let mut is_over = false;
    let (does, printed) = run(script, |does| match does {
        Does::Tells { .. } if !is_over => (Done::Told { is_alone: false }, Vec::new()),
        Does::Waits { .. } => {
            is_over = true;
            (Done::Told { is_alone: false }, vec![Change::Ends])
        }
        does => alone(does),
    });
    assert_eq!(printed, ["blocked", "0", "7 1"]);
    let names = names(&does);
    let turn = ["Comes", "Tells"];
    let wanted = [
        &turn[..],
        &["Waits", "Leaves"],
        &turn,
        &["Commits", "Leaves"],
    ]
    .concat();
    assert_eq!(names, wanted);
}
